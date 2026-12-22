# Native Rust integration verification matrix

Initial state: every product verification item is NOT_RUN. Source inspection during document preparation is recorded separately. The implementer must attach actual evidence before marking a check PASS.

## Evidence rules

Each result must identify the tested commit, relevant uncommitted diff identity, command/procedure, platform/toolchain/features, input/fixture identity, outcome, retained output path, and requirement IDs. A result from a modified tree must not be attributed solely to the base commit.

Use `PASS`, `FAIL`, `INTERRUPTED`, `BLOCKED`, or `NOT_RUN` for verification. A genuinely inapplicable subcase may use `N/A` with a predeclared reason; an unimplemented claimed capability cannot become N/A merely to avoid failure. Preserve historical outcomes with supersession links. Rerun affected checks after relevant implementation changes.

## Required checks

| ID | Check and trigger | Required evidence | Requirements |
| --- | --- | --- | --- |
| V01 | Native ownership and reachable code | Trace actual production calls to owned Rust algorithms; inspect changed dependency/features; demonstrate no foreign processing executable, C++/Python bridge, plugin-host substitution, placeholder, or unused integration module | SC-LIB-001, SC-LIB-003, SC-LIB-015, SC-LIB-016 |
| V02 | Input and metadata boundaries | Empty/short input, invalid rate, NaN/Inf, inconsistent lengths, unsupported channels, frame-versus-element accounting; original bytes unchanged; explicit derivative identity for authorized conversions | SC-LIB-007, SC-LIB-018 |
| V03 | Shared production/qualification route | For the same source identity and settings, compare selected implementation, effective analysis parameters, serialized evidence, and generated output through worker, engine, CLI, and qualification paths; preserve independent annotations/scoring outside the implementation under test | SC-LIB-003, SC-LIB-006, SC-LIB-016 |
| V04 | Parameter-only fresh rendering | Analyze a fixture, serialize approved parameters, release source buffers, then render in a fresh Rust process without source-file access; inspect schema and payload semantics for hidden PCM, measured phase, residuals, attacks, encoded fragments, or source-opening paths | SC-LIB-004, SC-LIB-005, SC-LIB-015 |
| V05 | Evidence immutability | Change voicing, microphone, room, and downstream settings; verify unchanged evidence hash and new appropriate render identity; explicit reanalysis creates a separate evidence revision | SC-LIB-005, SC-LIB-008, SC-LIB-013 |
| V06 | Frame and timing integrity | Exact full-render frame count/rate/origin; explicit excerpt metadata; boundary attacks, short final window, algorithmic latency, tail policy, FFT normalization, and no silent padding/truncation | SC-LIB-007, SC-LIB-018 |
| V07 | Cancellation and stale completion | Controlled overlap of jobs; replace source, Undo, cancel during long processing, and submit superseding parameters; reject stale results and guarantee terminal status without session corruption | SC-LIB-008, SC-LIB-012, SC-LIB-013 |
| V08 | Display isolation | Open/close measurements, refresh meters, hover, zoom, freeze, resize, and scroll; verify unchanged audio/evidence hashes, effective settings, and active revision; verify no unintended transport commands, an unchanged paused playhead, and normal audio-clock progression during active playback | SC-LIB-009, SC-LIB-011 |
| V09 | Stage scope and bypass | Exercise each bypass with settings retained; verify generated dry remains the Stage 2 target and all samples outside accepted edit bounds remain bit-identical; original monitoring never enters processed output | SC-LIB-002, SC-LIB-010 |
| V10 | Save/reload and compatibility | Preserve evidence, configuration, implementation/version, seed, metadata, parents, and artifact identity; reject corrupt/oversized data; report unknown implementation/schema; retain readability and prior artifacts after disabling a capability | SC-LIB-005, SC-LIB-008, SC-LIB-013 |
| V11 | Measurement correctness | Known peak/RMS/spectrum fixtures; silence and short-duration validity; rate/channel variants; applicable EBU loudness/true-peak vectors; JSON-safe undefined values; measurements leave stored audio unchanged | SC-LIB-007, SC-LIB-011, SC-LIB-018 |
| V12 | Musical boundary regressions | Guitar chords and ringing, low-register bass, bowed upper range, repeated attacks, slides/vibrato, frame-zero percussion, ghost notes, near-silence and quiet endings; verify observations and generated behavior | SC-LIB-002, SC-LIB-006, SC-LIB-014, SC-LIB-018 |
| V13 | Resource and worker behavior | Declared durations/rates/channels/hardware; measure time, peak memory, parameter size, cancellation response, bounded queue/cache behavior; no heavy work on GPUI callbacks or long session locks | SC-LIB-009, SC-LIB-012 |
| V14 | Recording-based fidelity | Licensed independently annotated development and held-out recordings; independent musical scoring; declared source/conditions; frozen metrics; retained generated audio and reports; expected labels never derived from the analyzer under test; scope-specific failures remain visible | SC-LIB-006, SC-LIB-014, SC-LIB-016 |
| V15 | Determinism and generated phase/noise | Same seed/configuration/build gives declared repeatability; record scope of determinism; inspect phase continuity and seeded independent noise; compare statistics across seeds without claiming cross-platform bit identity | SC-LIB-004, SC-LIB-008, SC-LIB-018 |
| V16 | Feature and platform boundaries | Core/default and `plugin-ffi` remain GPUI/device/UI-free; native desktop builds on tested supported host; additional target/device outcomes recorded independently | SC-LIB-001, SC-LIB-009, SC-LIB-012 |
| V17 | Actual application workflow | Import supported source, obtain evidence, save parameters, render fresh dry, publish revision, inspect measurements, compare/play/export, save/reopen; include failures and Candidate status | SC-LIB-008, SC-LIB-011, SC-LIB-013, SC-LIB-016 |
| V18 | Human review and honest recall | Retain reviewer/procedure/revision identity; separate raw and gain-matched audition; record remaining uncertainty; synchronize RECALL/STATUS/audit without converting unperformed checks into PASS | SC-LIB-014, SC-LIB-017 |

The fresh-process check is a test arrangement using SpectraCraft's own Rust code. The application must not gain a subprocess DSP backend. Process isolation alone cannot prove freshness because a malicious or mistaken packet could hide source audio; schema and semantic review remain required.

## Preserve current qualification criteria

The inspected `source-qualification/criteria.json` is version `1.0.0`. Recheck the current file before implementation. The existing numerical targets below apply only where the protocol declares the corresponding metric applicable. Sources: [R14](SOURCES.md).

| Existing metric | Inspected target |
| --- | --- |
| Pitched-note precision and recall | Each at least 0.95 |
| Pitched-note onset tolerance | 50 ms |
| Pitch tolerance | 50 cents; no octave folding |
| Offset tolerance | The configured combination of 50 ms minimum and 0.20 duration fraction |
| Continuous voiced-pitch accuracy | At least 0.95 within the declared 50-cent tolerance |
| Raw octave-error rate | At most 0.01; unresolved frames count as incorrect |
| False voicing on unvoiced/silent regions | At most 0.01 for each declared measure |
| Unpitched-hit precision and recall | Each at least 0.95, with 30 ms onset tolerance and ghost notes included |
| Technical gates | Unchanged original SHA-256; parameter round trip; deterministic repeat rendering; finite samples; declared headroom; exact frame count; applicable non-silence and bypass checks |

Do not silently add dynamic time warping, pitch correction, octave folding, per-note gain fitting, or hidden normalization to improve scores. Any new envelope, partial-trajectory, noise-statistics, or perceptual measure needs a written definition, applicability rule, and frozen target before held-out evaluation.

The existing criteria include a minimum non-silent RMS gate. Apply that gate only to appropriate non-silent cases; quiet legitimate content and silence need deliberate protocol handling rather than automatic deletion or hidden gain changes.

## Recording matrix

Generate rows from the current source catalog rather than inventing or hard-coding a replacement catalog. Each case must carry source profile, implemented capability, recording provenance/license, file hash, rate/channels/frames, annotations, development-versus-held-out role, applicable metrics, and listening status.

| Scope | Include in scoped evaluation |
| --- | --- |
| Human male/female solo voices | Actual low/high registers, vowels, consonants/breath, transitions, vibrato/glides, silence, quiet endings; no fixed pitch assumptions from labels |
| Plucked strings and guitar | Chords, repicks, sustained ringing, soft attacks, decay, dynamics, low-register bass where claimed |
| Bowed strings | Sustains, bow changes, vibrato, register transitions, quiet content, simultaneous structures where claimed |
| Woodwinds and brass | Breath/noise balance, sustained notes, articulated transitions, register changes, vibrato, muted/soft cases where claimed |
| Keyboards and pitched percussion | Concurrent notes, inharmonic components, attack/decay detail, long ringing where claimed |
| Unpitched percussion | Frame-zero hits, ghost notes, rolls/repeated hits, isolated and overlapping decays |
| Ensembles and other unsupported structures | Explicitly scoped implementation and separate evidence, or an honest unsupported result |

Missing recordings remain BLOCKED. Missing human review remains NOT RUN. Synthetic controls establish engineering behavior and must never be relabeled as real-recording qualification. A single pleasing guitar example is not evidence for all strings or voices.

## Suggested command sequence

Run commands from the repository root using the toolchains declared by the current repository. Record actual failures and missing SDKs. Do not silently change toolchains, downgrade pins, remove tests, or replace native work with a browser build.

```bash
git status --short
git rev-parse HEAD
rustc --version
cargo --version
cargo test --locked -p spectracraft-mono --lib --tests
cargo check --locked -p spectracraft-mono --no-default-features --features plugin-ffi
cargo test --locked -p spectracraft-mono --features bench
cargo check --locked -p spectracraft-gpui
cargo test --locked -p spectracraft-gpui
cargo fmt --all -- --check
node scripts/verify-source-manifest.mjs
```

Run the affected crate's Clippy gate and the applicable existing CI checks. Run the source-qualification command with real configured cases:

```bash
cargo run --locked -p spectracraft-mono --bin spectracraft-qa -- qualify-sources spectracraft-mono/source-qualification/manifest.json spectracraft-mono/source-qualification/criteria.json target/qualification-evidence/native-integration
```

Verify the current CLI usage before executing the command. Run a case filter only with an actual manifest case ID. Add focused Rust tests for changed behavior using the repository's existing test organization; do not create an unrelated test framework or introduce Python verification dependencies.

## Evidence record fields

For each check, retain: evidence ID; check and requirement IDs; tested commit; working-tree/diff identity; command or listening procedure; fixture hashes; toolchain/platform/features; actual outcome; summary; artifact/log paths; relevant limitations; and superseded-evidence IDs where applicable.

Aggregate phase PASS requires successful evidence for the phase's required scope. A documented blocker may permit independent implementation to continue, but a documented blocker does not count as a passing check.

## Current recorded snapshot (`record_revision: 11` — 2026-12-02)

Historical snapshot originally recorded in `STATUS.json` / `RECALL.md` (`record_revision: 11`) and `AUDIT_PROGRESS.md` (superseded by live [`STATE.json`](../../STATE.json)):

- **Automated Linux `x86_64` checks (`PASS` — engineering/unit/headless scope; fresh vs. imported runs strictly separated)**:
  - **Freshly executed in `record_revision: 11` (`rustc 1.100.1`)**: `cargo fmt --all -- --check` (`exit 0`), `spectracraft-mono` Clippy `-D warnings` on `loudness` and `plugin-ffi` (`exit 0`), `source_qualification` (`8/8 PASS`, incl. 3 new controls & monophonic chordal non-support check), `reperform` (`11/11 PASS`, incl. `semitone_legato_pulloff_splits_without_breaking_continuous_slide`), `plugin_host` (`7/7 PASS`) + UI-free `cargo tree` (`exit 0`, forbidden-UI grep `exit 1` with `0` matches), `native_audio_integration --features loudness` (`7/7 PASS` incl. child-process `V04`), `solo_instrument_verification` (`3/3 PASS` non-ignored + **`1/1 PASS`** `--ignored` `controlled_solo_instrument_real_archive_verification` against David Monniaux electric guitar `Slow_solo_20110108_ch0_mono.wav`), `spectracraft-qa` release build (`--no-default-features --features loudness`, `exit 0`), and `SOURCE-SHA256.json` (`69/69`, SHA-256 `13f0a8073ce1457ef4b315703238d18066f997faa45287acc2120e51073ea049` — file-digest consistency only, not runtime correctness) verified via both `node scripts/verify-source-manifest.mjs` and `spectracraft-qa verify-source` (`exit 0`).
  - **Imported historical runs on unmodified GPUI/Tauri/other core sources (`rustc 1.100.0`, `record_revision: 8`–`9`, not re-executed in this container)**: `apps/spectracraft-gpui` (`12/12` tests + strict Clippy `-D warnings` `PASS`), `src-tauri` (`10/10` tests + strict Clippy `-D warnings` `PASS`; initial `exit 101` failure retained in `task1-tauri-clippy-initial-fail.log`), and remaining `spectracraft-mono` suites (`--lib` `167/167`, `--tests` `63/63`).
- **Full dependency validation (`FAIL` overall while `advisories` fails; `cargo-deny 0.22.2` + RustSec `advisory-db` commit `9f3c50ad6a9b0dd1c74c5a15e16df52c7e29604c`)**:
  - Full `cargo deny --locked --offline ... check advisories bans licenses sources` (`unmaintained = "all"`): **`FAIL` (`exit 1`)** ([`/CRAFT_LIBS_MAINTENANCE.md`](../../CRAFT_LIBS_MAINTENANCE.md) §5) — **no matching vulnerability advisories detected in the checked graph**, `0` `warning[yanked]`, `0` `error[wildcard]`, and visible upstream `error[unmaintained]` advisories (`5` in root workspace, `4` in `spectracraft-mono --all-features`, `1` in `src-tauri`), traced directly from `cargo tree --locked -i` on unchanged `Cargo.lock` (`abca9566...`) and `src-tauri/Cargo.lock` (`95da492d...`). Non-advisory `check bans licenses sources` passes (`exit 0`). `rfd` remains pinned at `=0.15.4` pending interactive desktop file-dialog verification.
- **Real-recording vs. synthetic-control qualification, multi-OS, physical-device, and human-listening gates**:
  - **`V14` (Recording-based fidelity, `manifest.json` `v1.1.2` `b582e9af...`, frozen `criteria.json` `v1.0.0` `32e0ac43...`)**: **`FAIL` (`exit 1` — `pass_count=8, fail_count=2, blocked_count=0, not_run_count=9`)**, reported strictly separately for synthetic controls vs. real recordings:
    - **Synthetic engineering controls (`8` cases — reported separately from real recordings)**: **`8/8 PASS`** (`ctrl_guitar_plucked_arpeggio`, `ctrl_bass_low_register`, `ctrl_vocal_sustained_vowel`, `ctrl_unpitched_percussion_clicks`, `ctrl_true_silence`, `ctrl_guitar_semitone_legato`, `ctrl_bowed_cello_sustained`, `ctrl_woodwind_flute_sustained`; `human_review_status="NOT RUN"`). Monophonic single-F0 scorer explicitly does not claim simultaneous chordal note scoring.
    - **Real licensed recordings (`11` cases — reported separately from synthetic controls)**: `11/11` `asset_provenance_status="PASS"`, `technical_status="PASS"`, `application_surface_status="PARTIAL"` (`cli` executed; `desktop_gpui`, `tauri_packaged` unverified), `human_review_status="NOT RUN"`:
      - `real_guitarset_04_jazz1_200_b_solo_mic` (reclassified `validation -> development`, `635,040` frames = `14.400000 s`, `65` JAMS notes): pre-fix `precision=0.7581 (47/62), recall=0.7231 (47/65), offset_precision=0.6613, offset_recall=0.6308, frame_acc=0.8792, false_voicing_unvoiced=0.1302` -> post-1-semitone-fix **`musical_status="FAIL"`** (`precision=0.8000 (60/75), recall=0.9231 (60/65), offset_precision=0.7467 (56/75), offset_recall=0.8615 (56/65), frame_acc=0.8742, false_voicing_unvoiced=0.1302, octave_err=0.0`).
      - `real_guitarset_00_bn1_129_eb_solo_mic` (untouched held-out `validation`, Player `00` fingerstyle Bossa Nova, `984,506` frames = `22.324399 s`, `71` JAMS notes): **`musical_status="FAIL"`** (`precision=0.6667, recall=0.6761, offset_precision=0.3889, offset_recall=0.3944, frame_acc=0.5784, octave_err=0.0433, false_voicing_unvoiced=0.2500`).
      - `9` unannotated real recordings (`Monniaux` electric guitar, `4` VocalSet, `Medley` violin, `Pàmies-Vilà` `G2/D3/A3` cello, `Medley` flute & clarinet): `musical_status="NOT RUN"`, `overall_automated_status="NOT RUN"`.
  - **`V16` & `V17` (Multi-OS builds, interactive desktop GPU window, file dialogs, physical audio hardware, packaged Android/iOS devices)**: **`NOT_RUN`** outside headless Linux `x86_64` test harnesses (`DISPLAY`/`WAYLAND_DISPLAY`, `/dev/snd`, `/dev/dri`, `pkg-config`, Android/iOS SDKs absent).
  - **`V18` (Human raw and gain-matched listening review)**: **`NOT_RUN`**.

## Current recorded snapshot (`record_revision: 12` — 2026-12-03, Checkpoint6 Preservation & Full Fresh Verification)

Historical snapshot originally recorded in `STATUS.json` / `RECALL.md` (`record_revision: 12`; superseded by live [`STATE.json`](../../STATE.json)) and [`/docs/checkpoints/checkpoint6/`](../checkpoints/checkpoint6/), preserving historical `record_revision <= 11` records:

- **Source & Checkpoint Identity**:
  - Pre-compilation archive `checkpoints/checkpoint6b-recovered-source.tar.gz` (`03dc735ced1b5e27a2cfa03bd9018145b622104ca20e9c719149bd20f65b02a3`, `270/270` files extracted & verified); post-Section-3 engine archive `checkpoints/checkpoint6c-post-section3-engine.tar.gz` (`9461742d0f356152c2e490a8b0f48f8c500c18772abee32f8b42f1e1a218a44d`); final `spectracraft-mono/SOURCE-SHA256.json` (`69/69`, SHA-256 `fbb990fdde068328aad29f251e83fb4ce7bd1dd493a84b1c3b63868a46460868`); unchanged `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), and `criteria.json` (`32e0ac43...`); `manifest.json` `v1.2.0` (`3898076b...`, `22` cases); and `coverage-matrix.json` (`d7cf379e...`, `138` sources across `15` capability classes and `17` renderer classes).
  - Prior interrupted `cargo test --locked -p spectracraft-mono --tests --no-run` from the earlier December 3 container run is recorded explicitly as historical **`INTERRUPTED`** (resolved in `record_revision: 12` via `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0` per-target execution).
- **Freshly Executed Automated Linux `x86_64` Gates (`rustc 1.100.0 (0ef1bc386 2026-11-09)` — all executed directly against final `reperform.rs` `9421967cc7eb...`)**:
  - **`spectracraft-mono`**: `--lib` **`174/174 PASS`** (`02b-mono-lib-full-174.txt`, incl. `section3_wide_window_boundary_recovery_preserves_discontinuity_and_edge_cases`, `section6_independent_scorer_audit_without_production_renderer`, and `all_138_sources_map_without_guitar_defaulting_and_separate_acoustic_passbands`); all **15/15** integration test targets executed individually **`64/64 PASS, 1 ignored`** (`03-01`..`03-15`) + `native_audio_integration --features loudness` **`7/7 PASS`** (`03-02b`, incl. fresh child-process `V04`) + `--ignored` real-archive `solo_instrument_verification` **`1/1 PASS`** (`05b`) + `plugin_host` **`7/7 PASS`**, UI-free `plugin-ffi` `cargo tree` **`PASS`**, `aarch64-linux-android` cross-check **`PASS`**, `bench` (`2/2`), `loudness metrics` (`3/3`), minimal `--no-default-features` (`3/3`) (`03-16`), and strict Clippy `-D warnings` + `cargo fmt` **`PASS`** (`02c`).
  - **`apps/spectracraft-gpui` (sole native desktop)**: `cargo check` + workspace GPUI guardrail **`PASS`** (`04a`), strict Clippy `--all-targets -- -D warnings` + `cargo fmt` **`PASS`** (`04b`), **`12/12` tests `PASS`** (`04c`), and native executable `cargo build --locked -p spectracraft-gpui` **`PASS`** (`97 MiB`, SHA-256 `6eadd278bcf9056e96ba39b2e78433ccfc4fbeaf21cd5438c5ebe20ff3e9e9f8`, `04d`).
  - **`src-tauri` (mobile-only host check, separate from Android/iOS device qualification)**: `cargo check` **`PASS`** (`04f`), strict Clippy `--all-targets -- -D warnings` + `cargo fmt` **`PASS`** (`04g`), and **`10/10` IPC/restore/security tests `PASS`** (`04h`).
- **Separated 22-Case Qualification (`manifest.json` `v1.2.0`, `V14` -> `FAIL`; individual JSONs in `docs/checkpoints/checkpoint6/qualification-cases/01..22-*.json` & `qualification-report-v1.2.0.json`)**:
  - **Synthetic engineering controls (`11` cases — reported separately)**: **`11/11 PASS`** (`1.0` precision/recall/offset/frame accuracy, `0.0` octave/false-voicing).
  - **Real licensed recordings (`11` cases — reported separately)**: `11/11` `asset_provenance_status="PASS"`, `technical_status="PASS"`, `application_surface_status="PARTIAL"` (`cli` executed; `desktop_gpui` & `tauri_packaged` `NOT RUN`), `human_review_status="NOT RUN"`:
    - Development `real_guitarset_04_jazz1_200_b_solo_mic`: **`musical_status="FAIL"`** (`precision=0.8000, recall=0.9231, offset_precision=0.7467, offset_recall=0.8615, frame_acc=0.8730, octave_err=0.0, false_voicing_unvoiced=0.1023`).
    - Held-out validation `real_guitarset_00_bn1_129_eb_solo_mic`: **`musical_status="FAIL"`** (`precision=0.6761, recall=0.6761, offset_precision=0.3944, offset_recall=0.3944, frame_acc=0.5751, octave_err=0.0433, false_voicing_unvoiced=0.2361`).
    - `9` unannotated real recordings (`Monniaux`, `4` VocalSet, `Medley` violin/flute/clarinet, `Pàmies-Vilà` cello): **`musical_status="NOT RUN"`**.
  - **External / Host / Human Gates**: full `cargo-deny` (`FAIL` on upstream `unmaintained` advisories; `0` vulnerability advisories); multi-OS & physical GPU/audio/dialog/mobile device execution (`V16`/`V17` **`NOT_RUN`**); human listening review (`V18` **`NOT_RUN`**).

## Current recorded snapshot (`record_revision: 13` — 2026-12-03, Checkpoint6 Continuation Contract: Priorities 1–5)

Historical snapshot originally recorded in `STATUS.json` / `RECALL.md` (`record_revision: 13`; superseded by live [`STATE.json`](../../STATE.json)), [`/docs/checkpoints/checkpoint7/`](../checkpoints/checkpoint7/), and the separate recoverable qualification evidence archive `checkpoints/checkpoint7-qualification-evidence-pack.tar.gz`, preserving historical `record_revision <= 12` records:

- **Source, Baseline & Evidence-Pack Identities**:
  - Untouched published baseline `checkpoints/checkpoint6-verified-handoff.tar.gz` (`6b8dd0dafa890cc51ce5e5f72bf1b09f3abbe37e170da89d14fac0ba74f20b01`; ledger `checkpoints/PUBLISHED_CHECKPOINT6_BASELINE.json` `fb4bbab3...`); final `spectracraft-mono/SOURCE-SHA256.json` (`69/69`, SHA-256 `06391b336173682a800f308ef807ea5b0dc019f6c3496c72586f9157f5332d9b`); unchanged `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `manifest.json` `v1.2.0` (`3898076b...`), `coverage-matrix.json` (`d7cf379e...`), and frozen `criteria.json` (`32e0ac43...`).
  - Separate recoverable qualification evidence archive `checkpoints/checkpoint7-qualification-evidence-pack.tar.gz` (`5e124b10fb6256e09e238bc87a84e21cb8972c420a35caed70129072219641a3`, `121/121` files verified against `docs/checkpoints/checkpoint7/qualification-evidence-pack-files.sha256` `47ba62df...`, retaining all `22` `dry_candidate.wav`, `cues.json`, `mismatch-table.{json,tsv}`, `annotations/`, `scorer-identity.json`, and `original-recordings-hashes.json` outside source tarballs).
- **Identical-Scorer Attribution, Multi-Pitch/Contour/Resonance Evaluator & Cross-Family Fixes (`Priorities 1–3`)**:
  - **Priority 1 (`PASS`)**: Evaluated `checkpoint5` and `checkpoint6` under identical independent scorers (`v1.0.0`, `v1.1.0`, `v2.0.0`) before modifying `reperform.rs` (`priority1-checkpoint5-vs-checkpoint6-identical-scorer-attribution.json` `f54c96e9...`).
  - **Priority 2 (`PASS`)**: Added exact `f64` FFT + prefix-sum YIN (`45x` faster, algebraically identical), `K=4` multi-pitch estimation + event matching (`mismatch-table.{json,tsv}`, zero octave folding, zero DTW), reference-vs-dry continuous contour evaluation, and `±20 ms` timestamp-aligned separation of causal physical resonance decay vs false excitation.
  - **Priority 3 (`PASS` engineering / `V14` remains `FAIL` on GuitarSet chords)**: Under identical `v2.0.0` scorer (`priority3-checkpoint5-vs-checkpoint7-identical-scorer-comparison.json` `91d4fbfd...`, zero held-out tuning): `violin_track190` (`development`) `50c` `0.1212 -> 0.6500` (`1584.09c -> 2.60c` median, `false_excitation` `0.0117 -> 0.0000`); untouched `validation` `pamies_vila_cello` `50c` `0.9811` (`0.66c` median, `pitch_velocity_correlation` `0.4423 -> 0.5269`, `false_excitation` `0.0211 -> 0.0060`); `flute_track161` (`development`) `50c` `0.9856` (`envelope_correlation` `0.9168 -> 0.9500`, `false_excitation` `0.0000`); untouched `validation` `clarinet_track200` `50c` `1.0000` (`envelope_correlation` `0.7844 -> 0.9821`); all `7/11` guitar + solo-voice cases **100% bit-identical**; `2` annotated GuitarSet polyphonic cases remain `musical_status="FAIL"` (`04_Jazz1` mono `0.8000/0.9231`, multi-pitch `0.5876/0.8769`; `00_BN1` mono `0.6761/0.6761`, multi-pitch `0.4167/0.4225`) and `9` unannotated real recordings remain `musical_status="NOT RUN"`.
- **Freshly Executed 3-Crate Rust & Refinement Workspace Gates (`rustc 1.100.0 (0ef1bc386 2026-11-09)`)**:
  - **`spectracraft-mono`**: `--lib` **`177/177 PASS`**, all **15/15** integration test suites **`64/64 PASS`** (incl. composable `NoteEditPatch` pitch/center/damping/level/mute + `Reset Note` + Undo/Redo + `.scproj` save/reopen) + `--ignored` real-archive Monniaux guitar **`1/1 PASS`**, `plugin-ffi` **`7/7 PASS`** + UI-free `cargo tree` **`PASS`** + `aarch64-linux-android` check **`PASS`**, strict Clippy `--all-targets -- -D warnings` (`0` warnings) + `cargo fmt` **`PASS`**, `SOURCE-SHA256.json` (`69/69`) **`PASS`**.
  - **`apps/spectracraft-gpui` (sole native desktop)**: strict Clippy `--all-targets -- -D warnings` (`0` warnings) + `cargo fmt` **`PASS`**, **`14/14` tests `PASS`** (incl. `overview_and_split_compare_lane_layout_partitions_cleanly` and `gpui_cascading_navigation_compare_view_and_reversible_note_refinement`), native binary build **`PASS`** (`97 MiB`).
  - **`src-tauri` (mobile-only host check)**: strict Clippy `--lib --bins --tests -- -D warnings` (`0` warnings) + `cargo fmt` **`PASS`**, **`10/10` tests `PASS`**.
  - **External / Host / Human Gates**: `cargo-deny` binary `NOT_RUN` in current container (unchanged lockfiles retain `FAIL` on upstream `unmaintained` advisories with `0` vulnerability advisories); multi-OS & physical GPU/audio/dialog/mobile device execution (`V16`/`V17` **`NOT_RUN`**); human listening review (`V18` **`NOT_RUN`**).

## Current recorded snapshot (`record_revision: 14` — 2026-12-04, Checkpoint8 Published Source Recovery, `A0`/`A1` Qualification & Engineer Workflow Audit)

Historical snapshot originally recorded in `STATUS.json` / `RECALL.md` (`record_revision: 14`; superseded by live [`STATE.json`](../../STATE.json)), [`/docs/checkpoints/checkpoint8/`](../checkpoints/checkpoint8/), and the separate recoverable qualification evidence archives `checkpoints/checkpoint8-qualification-evidence-pack.tar.gz` and `checkpoints/checkpoint7-reconstructed-qualification-evidence-pack.tar.gz`, preserving historical `record_revision <= 13` records:

- **Commit Lineage, Source Manifest & Evidence-Pack Identities**:
  - Reconciled GitHub `main` (`https://github.com/trip3980/spectracraft`): `Checkpoint7` `e127d9c4fbcb3d609839d3cc615c92e01a694c83` -> broken `Checkpoint8` `428295393c8dc7ca0a781448a718d39c66dd4c1d` (GitHub Actions Run `47226914333`: `9/9` jobs failed) -> published repair `5e4142b443ac96c341968dac20456bc62b135969` (GitHub Actions Run `47316889862`: `6/10` jobs `PASS`).
  - Applied two post-`5e4142b` fixes (`docs/checkpoints/checkpoint8/post-5e4142b-fixes.patch`): (1) refreshed `spectracraft-mono/SOURCE-SHA256.json` (`69/69`, SHA-256 `046b207ccd2dd569698fc8e094464e2ca5db487df0317c910b9011906beae125`), and (2) fixed `apps/spectracraft-gpui/src/app.rs` (`gpui_priority6_explicit_targets_chord_editing_audition_and_cascading_menus`) to stop active CoreAudio audition playback before asserting full-take cursor restoration (`0.42s`). Unchanged `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `manifest.json` `v1.2.0` (`3898076b...`), `coverage-matrix.json` (`d7cf379e...`), and frozen `criteria.json` (`32e0ac43...`).
  - Independently compiled `e127d9c4` and reconstructed all `121/121` inner files of Checkpoint7's qualification evidence pack byte-for-byte against `docs/checkpoints/checkpoint7/qualification-evidence-pack-files.sha256` (`47ba62df...`, `exit 0`), retained in `checkpoints/checkpoint7-reconstructed-qualification-evidence-pack.tar.gz` without falsifying historical outer gzip header digest `5e124b10...`.
- **Freshly Executed Local Linux `x86_64` & GitHub Actions Run `47316889862` Multi-OS Gates (`rustc 1.100.0 (0ef1bc386 2026-11-09)`)**:
  - **`spectracraft-mono`**: `--lib` **`182/182 PASS`**, all **15/15** integration test targets **`64/64 PASS`** + `--ignored` real-archive Monniaux guitar **`1/1 PASS`**, `plugin-ffi` **`7/7 PASS`** + UI-free `cargo tree` **`PASS`**, `bench` (`2/2`), `loudness metrics` (`3/3`), strict Clippy `-D warnings` (`0` warnings) + `cargo fmt` **`PASS`**, `SOURCE-SHA256.json` (`69/69`) **`PASS`**, and fresh child-process `spectracraft-qa render-dry-source` after deleting real Medley-solos-DB flute WAV **`PASS`** (`V04`, `original_audio_opened: false`, bit-identical `b305a44d...`; log `docs/checkpoints/checkpoint8/logs/fresh_process_v04_cli_real_recording.log`). GitHub Actions `Android aarch64` (`144986119012`) and `iOS aarch64` (`144986119044`) core cross-checks **`PASS`**.
  - **`apps/spectracraft-gpui` (sole native desktop)**: Linux `x86_64` strict Clippy `--all-targets -- -D warnings` (`0` warnings) + `cargo fmt` **`PASS`**, **`18/18` tests `PASS`** post-macOS audition fix (`docs/checkpoints/checkpoint8/logs/gpui_tests_post_macos_audition_fix.log`) + GitHub Actions Linux job (`144986118988`) **`PASS`**; macOS Apple Silicon (`144986118674`) `cargo check` **`PASS`** / `5e4142b` `cargo test` **`FAIL` (`exit 101`)** (root-cause CoreAudio audition stop fixed locally in `app.rs`, pending macOS CI re-run); Windows `x86_64` (`144986119128`) `cargo check` **`PASS`** / `cargo test` **`FAIL` (`exit 1`)** despite `/STACK:8388608`.
  - **`src-tauri` (mobile-only host check)**: Linux (`144986119000` + local) & macOS (`144986119023`) strict Clippy `-D warnings` + `cargo fmt` **`PASS`**, **`10/10` tests `PASS`**.
  - **Full `cargo-deny` (`Job 144986119217`)**: **`FAIL` (`exit 1`)** across all 3 split steps on the documented `5`/`4`/`1` upstream `error[unmaintained]` advisories with **`0` vulnerability advisories**, `0` wildcards, and `0` yanked crates.
- **Separated 22-Case `A0` (`--pitch-placement off`) & `A1` (`--pitch-placement on`) Qualification (`V14` -> `FAIL`, Scorer `v2.1.0-multipitch-contour-coverage-resonance`)**:
  - Preserved in `checkpoints/checkpoint8-qualification-evidence-pack.tar.gz` (`a0` `121` files `eac54a2b...`; `a1` `121` files `15e31d75...`) + `comparison-checkpoint7-vs-checkpoint8-a0-a1.json` (Note Consistency OFF, zero manual patches):
  - **Synthetic engineering controls (`11` cases — reported separately)**: **`11/11 PASS`** in both `A0` and `A1`.
  - **Real licensed recordings (`11` cases — reported separately)**: `11/11` `asset_provenance_status="PASS"`, `technical_status="PASS"`; VocalSet `correct_reference_pitch_coverage` gains across all 4 singers (`male4` `0.9137->0.9620`, validation `male10` `0.4689->0.8487` `A0` / `0.8542` `A1`, `female1` `0.7286->0.9187`, validation `female9` `0.8958->0.9213`); violin `track190` restored voiced frames (`20->127/121`, `env_corr` `0.3151->0.9800`, `cov50` `0.1074->0.1653`) while exposing `640/850/1277 Hz` double-stop + Tartini subharmonic mismatch (`cond50` `0.1724`); `5` cases (`Monniaux`, `04_Jazz1`, `00_BN1`, `cello`, `clarinet`) `100%` bit-identical to `Checkpoint7` in `A0`; `2` annotated GuitarSet polyphonic cases remain **`musical_status="FAIL"`** (`04_Jazz1` mono `0.8000/0.9231` `A0`, `0.7895/0.9231` `A1`, `K=4` multi-pitch `0.7536/0.8000` `A0` -> `0.7794/0.8154` `A1`; `00_BN1` mono `0.6761/0.6761` `A0` -> `0.6857/0.6761` `A1`, `K=4` multi-pitch `0.5873/0.5211` `A0` -> `0.6129/0.5352` `A1`); `9` unannotated real cases remain **`musical_status="NOT RUN"`**; interactive GPU/audio/dialog/mobile hardware (`V16`/`V17`) and `V18` human listening remain **`NOT RUN`**.

## Current recorded snapshot (`record_revision: 15` — 2026-12-04, Checkpoint9 Clean-Source Acoustic Intelligence `SC-ACOUSTIC-01`, Windows MSVC GPUI Clippy Fix & Staged Qualification)

Historical snapshot originally recorded in `STATUS.json` / `RECALL.md` (`record_revision: 15`; superseded by live [`STATE.json`](../../STATE.json)), [`/docs/checkpoints/checkpoint9/`](../checkpoints/checkpoint9/), `docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256` (`76453626...`, `121/121` files verified), and `checkpoints/checkpoint9-qualification-evidence-pack.tar.gz.sha256` (`2bbf1868...`), preserving historical `record_revision <= 14` records:

- **Baseline Reconciliation (`95df49db749a`) & Live CI (`Run 47383021593`)**:
  - `8/10` GitHub Actions jobs `PASS` on `95df49d` (confirming `macOS GPUI` `145215880051` and `Windows GPUI` `145215879902` Step 7 `cargo test` `PASS`); reproduced and resolved the `Windows GPUI` Step 8 strict Clippy failure (`clippy::needless_bool` at `spectracraft-mono/src/app_session.rs:3843`) via `cargo clippy --locked --offline -p spectracraft-gpui --all-targets --target x86_64-pc-windows-msvc -- -D warnings` (`PASS`, `0` warnings).
  - Unchanged `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `criteria.json` (`32e0ac43...`), and `manifest.json` `v1.2.0` (`3898076b...`); refreshed `spectracraft-mono/SOURCE-SHA256.json` (`70/70`, `953d8db6fd0968633f04ec675fdfff8521b29c0f01ce28ff0fb0213677fbeb77`).
- **Fresh 3-Crate Rust, Cross-Target & Rendered-WAV Verification (`rustc 1.100.0`)**:
  - **`spectracraft-mono`**: `--lib` **`182/182 PASS`**, **16/16** integration suites **`79/79 PASS`** (incl. **`15/15`** `acoustic_fundamental_regressions`) + `--ignored` Monniaux real archive **`1/1 PASS`**, `plugin-ffi` **`7/7 PASS`** + UI-free `cargo tree` **`PASS`**, `bench` (`2/2`), `loudness metrics` (`3/3`), `aarch64-linux-android` `--no-default-features` **`PASS`**, strict Clippy `-D warnings` + `cargo fmt` **`PASS`**, fresh-process `V04` CLI `render-dry-guitar` after deleting input WAV **`PASS`**.
  - **`apps/spectracraft-gpui`**: **`19/19` tests `PASS`** (incl. `gpui_checkpoint9_chromatic_consistency_and_initial_50pct_strength_reconciliation`), Linux & Windows MSVC (`x86_64-pc-windows-msvc`) strict Clippy `-D warnings` **`PASS`**, `cargo fmt` **`PASS`**.
  - **`src-tauri`**: **`10/10` tests `PASS`**, strict Clippy `-D warnings` + `cargo fmt` **`PASS`**.
  - **Rendered-WAV Frequency Comparator (`verify-rendered-frequencies.py`, `37` `CC BY 4.0` studio cases + `violin_track190`)**: `35/36` monophonic + `1/1` polyphonic clean studio cases `PASS` (`bassoon_e4` `+1199.3c -> -4.4c`, `piano_c2` `+1223.8c -> +25.1c`, `tuba_fs1_pp` `0% -> 88.9% cov`, `contrabass_e1` `4.9% -> 0.0% oct`, `violin_track190` `638+851 Hz` `3:4` double-stop `2/2` voices `1.000` recall, VocalSet `0.00c` delta).
- **Independent `qualify-sources` (`V14` -> `FAIL`, `SC-ACOUSTIC-01` -> `In Progress` / `INCOMPLETE`)**:
  - Canonical 22-case `manifest.json`: `pass=11, fail=2, blocked=0, not_run=9` in `A0` & `A1` (`11/11` synthetic `PASS`, `11/11` real `technical_status="PASS"`, `2` `GuitarSet` polyphonic room-mic `musical_status="FAIL"`, `9` unannotated real `musical_status="NOT RUN"`).
  - Supplemental 37-case `clean-reference-manifest.json`: `fail_count` improved `25 -> 22` (`not_run=15` passing all automated gates awaiting human listening; `22` cases open on `±50ms` bow/decay boundary tolerances). Live GitHub CI push re-run, `cargo-deny` upstream `unmaintained` advisories (`0` vulnerabilities), `V16`/`V17` hardware, and `V18` human listening remain open/`NOT_RUN`.

## Current recorded snapshot (`record_revision: 16` — 2026-12-05, Checkpoint9 Continuation: `SC-EVIDENCE-01`, Polyphonic Evaluator `v2`, 4-Way Attribution, Untouched Holdout & Regression Corrections)

Historical snapshot originally recorded in `STATUS.json` / `RECALL.md` (`record_revision: 16`; superseded by live [`STATE.json`](../../STATE.json)), [`/docs/checkpoints/checkpoint9/FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.md`](../checkpoints/checkpoint9/FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.md), Git-tracked `checkpoints/checkpoint9-rev16-verified-handoff.tar.gz` (+ `.sha256`) and [`/docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256`](../checkpoints/checkpoint9/qualification-evidence-pack-files.sha256) (`a035ca14...`, `121` files), and the qualification-run extraction-verified WAV packs (kept out of Git source commits per `.gitignore`: `checkpoint9-rev16-qualification-evidence-pack.tar.gz` `9ad369c2...`, `checkpoint9-rev16-clean-and-holdout-rendered-evidence.tar.gz` `b848ae25...`, and `reproduced-59acdba6-qualification-evidence-pack.tar.gz` `6a55f322...`), preserving historical `record_revision <= 15` records:

- **Baseline Reconciliation (`59acdba6bb51f5a8eac86723f30431b78b09bd95`) & Live CI (`Run 47441837228`)**:
  - `8/10` GitHub Actions jobs `PASS` on `59acdba6`; `Sole Native GPUI Desktop (Windows x86_64)` test contention addressed in `.github/workflows/desktop-ci.yml` via `-- --test-threads=1` (pending live Windows CI re-run); `cargo-deny` remains `FAIL` (`exit 1`) on `5/4/1` upstream `unmaintained` advisories (`0` vulnerability advisories).
  - Unchanged `Cargo.lock` (`abca9566...`), `src-tauri/Cargo.lock` (`95da492d...`), `criteria.json` (`32e0ac43...`), `manifest.json` `v1.2.0` (`3898076b...`), and `clean-reference-manifest.json` `v1.0.0` (`994efc5d...`); refreshed `spectracraft-mono/SOURCE-SHA256.json` (`70/70`, `feb9413b848e6afea54a28ed1d7bbcb8c554d0bb8075902c6f61ca8d40f17cf5`).
- **Fresh 3-Crate Rust, Cross-Target, Evaluator `v2` & Untouched-Holdout Gates (`rustc 1.100.0`)**:
  - **`spectracraft-mono`**: `--lib` **`183/183 PASS`** (incl. `4:5:6` virtual chord subharmonic detection in `metrics.rs`), `15/15` integration binaries **`83/83 PASS`** (incl. **`19/19`** `acoustic_fundamental_regressions`), `plugin-ffi` **`7/7 PASS`** + UI-free `cargo tree` **`PASS`**, `aarch64-linux-android` & `x86_64-pc-windows-msvc` `--no-default-features` **`PASS`**, strict Clippy `-D warnings` + `cargo fmt --check` **`PASS`**.
  - **`apps/spectracraft-gpui`**: **`20/20` tests `PASS`** (incl. revision-bound 6-stage `Meas -> Neutral -> Ctx -> Man -> Req -> Rendered pitch` lineage & `35%` `note_consistency_strength` preservation), strict Clippy `-D warnings` + `cargo fmt --check` **`PASS`**.
  - **`src-tauri`**: **`10/10` tests `PASS`**, strict Clippy `-D warnings` **`PASS`**.
  - **Independent Evaluator `v2` (`scripts/test-independent-evaluators.py` `6/6 PASS`) & 4-Way Attribution (`59acdba6` vs `rev 16`, `A0`)**: `clean_pianotriad_e4_major_triad` `v2` simultaneous 3-voice coverage `62.90% -> 74.19%` (`+11.29%`), `real_medley_solos_flute_track161` pitch coverage `83.02% -> 95.28%` (`v1` within-50c `75.00% -> 90.48%`), `clean_qm_piano_c4/c5/c2_isolated` `env_corr` `0.7653->0.9112` / `0.9411->0.9975` / `0.5340->0.8754`, `ctrl_percussion_vibraphone_pitched` `env_corr` `0.9569 -> 0.9903`, `real_medley_solos_violin_track190` contour raw octave error `75.45% -> 65.09%` (`v2` dyad coverage `0.8710 -> 0.7097`), and **`6/6` uninspected `CC BY 4.0` `untouched_holdout` recordings** `technical_status="PASS"` (`87.18%–100.0%` `v1` and `90.29%–100.0%` `v2` within-50c).
- **Independent `qualify-sources` (`V14` -> `FAIL`, `SC-ACOUSTIC-01` -> `In Progress` / `INCOMPLETE`)**:
  - Canonical 22-case `manifest.json`: `pass=11, fail=2, blocked=0, not_run=9` in `A0` & `A1`; Clean 37-case `clean-reference-manifest.json`: `12` musical `PASS`, `22` musical `FAIL`, `3` musical `NOT RUN` (`0` overall automated `PASS`, `15` overall `NOT RUN`). Live GitHub CI push re-run, `cargo-deny` upstream `unmaintained` advisories, `V16`/`V17` hardware, and `V18` human listening remain open/`NOT_RUN`.

## Permanent Research Principles (`B1`–`B11`) Verification Mapping

Authoritative governance and equations live in [`.agents/AGENTS.md`](../../.agents/AGENTS.md) and [`../MATH_SPEC.md`](../MATH_SPEC.md), with experiment records in [`../research/EXPERIMENT_REGISTRY.json`](../research/EXPERIMENT_REGISTRY.json). External pilot figures, drafts, synthetic fixtures, and absent recordings never promote a check to production `PASS`.

| Principle | Linked Existing Checks | Proposed Research Check & Current Status |
| --- | --- | --- |
| `B1` Preserve the event | `V06`, `V12`, `CSB-*` (`40/40 PASS`) | Natural pluck-null & gap fidelity on real recordings (`RD-RESEARCH-001/003`: `NOT_RUN`) |
| `B2` Native Rust & GPUI | `V01`, `V08`, `V09`, `V16` | Keep experimental `measured_harmonics` opt-in (`ACTIVE`) |
| `B3` Source-free rendering | `V04`, `V15` | Fresh-process `render-bundle` replay from saved `DynamicPerformanceBundle` (`IN_PROGRESS` synthetic; real WAV `BLOCKED`) |
| `B4` Separate knowledge/performance/design | `V05`, `V10` | Shared calibration rollback & zero session leakage (`NOT_RUN`) |
| `B5` Model motion through time | `V11`, `V12` | Controlled 4-way (`static/dynamic × texture off/on`) & one-variable ablations (`BLOCKED` on real corpus) |
| `B6` Observation vs inference vs invention | `V14`, `V18` | Separate raw markers vs derived kinematics; verify sync before causal claims (`NOT_RUN`) |
| `B7` Protect against false repair | `V09` | Paired blind/accurate/offset/sham/user-marked damage localization (`NOT_RUN`) |
| `B8` Keep scientific claims separate | `V14`, `V15`, `V18` | Maintain distinct statuses across repeatability, fidelity, identity, prediction, creation, listening (`ACTIVE`) |
| `B9` Learn responsibly | `V01`, provenance audits | Literature/prior-art matrix & blank-session creation (`NOT_RUN`) |
| `B10` Preserve continuity | `SOURCE-SHA256.json` (`72/72`), checkpoints | `node scripts/verify-research-docs.mjs` + cold-start rehearsal (`ACTIVE`) |
| `B11` Autonomous steps | `V04`, `V14`, `V18` | Blind vs assisted matched-settings string test; `V18` remains `NOT_RUN` (`BLOCKED` on real corpus) |




