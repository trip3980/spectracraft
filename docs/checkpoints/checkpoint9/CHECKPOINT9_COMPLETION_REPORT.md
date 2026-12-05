# Checkpoint 9 — Completion & Honest Readiness Report (`record_revision: 15`)

- **Date**: `2026-12-04`
- **Starting Baseline Commit**: `95df49db749ad78b98c941b8aa870cb738176fcf` (`Checkpoint8`, GitHub Actions Run `47383021593`: `8/10` jobs `PASS`)
- **Unchanged Lockfiles & Qualification Contracts**:
  - `Cargo.lock`: `abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc`
  - `src-tauri/Cargo.lock`: `95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558`
  - `spectracraft-mono/source-qualification/criteria.json`: `32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96`
  - `spectracraft-mono/source-qualification/manifest.json` (`v1.2.0`): `3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd`
- **Updated Source Manifest**:
  - `spectracraft-mono/SOURCE-SHA256.json` (`70/70` entries): `953d8db6fd0968633f04ec675fdfff8521b29c0f01ce28ff0fb0213677fbeb77`

## 1. Summary of Changed Rust Modules & Scripts

1. **`spectracraft-mono/src/reperform.rs`**:
   - Implemented research-backed clean-source fundamental identification (`SC-ACOUSTIC-01`) strictly inside the default `A0` (`PitchPlacementMode::Off`) acoustic analysis path:
     - Exact normalized YIN CMNDF (`de Cheveigné & Kawahara 2002`) combined with Klapuri (`2006`) compressed harmonic salience (`amp^0.60`), stiff-string inharmonicity (`f_k = k * f0 * sqrt(1 + B * k^2)`), `H1/H2` virtual-subharmonic guard (`low2_pw < 0.025 * matched_pw`), low-register `<= 115 Hz` odd-period periodicity rescue, and multi-voice harmonic ownership + secondary-voice semitone-step segmentation (`sec_cuts`).
   - Zero changes to `voice_model.rs`, `A1` (`PitchPlacementMode::On`), `NoteConsistency`, manual patches, or `criteria.json`.
2. **`spectracraft-mono/src/app_session.rs`**:
   - Extracted `same_file_inode_unix(&na, &nb)` (`#[cfg(unix)]` / `#[cfg(not(unix))]`) in `paths_refer_to_same_file` to resolve the Windows MSVC `clippy::needless_bool` failure (`GitHub Actions Run 47383021593` Job `145215879902` Step 8).
3. **`spectracraft-mono/tests/acoustic_fundamental_regressions.rs`**:
   - Added **15** deterministic source-free clean-signal acoustic fundamental regression tests covering all `Priority 6.5` failure modes (weak/missing `H1`, dominant `H3` formant, odd-harmonic cylindrical reed, quiet `pp` low brass + room floor, low struck piano partial suppression, `3:4` bowed double-stop, `4:5:6` major triad virtual-bass rejection, genuine octave leap, continuous glide/bend, vibrato preservation, legato transition, natural harmonic series, and passive decay vs active repluck).
4. **`apps/spectracraft-gpui/src/app.rs` & `apps/spectracraft-gpui/src/inspector.rs`**:
   - Wired `PitchInterpretationConfig::INITIAL_SPEC_CONSISTENCY_STRENGTH` (`0.50` = `50%`) on interactive `OFF -> ON` toggle while preserving `0.35` backward-compatible deserialization; exposed `NoteConsistencyTargetMode::Chromatic` in both Inspector and `Reconstruct` menu; added 4-stage `Meas -> Interp -> Man -> Rend` Hz lineage readout and `gpui_checkpoint9_chromatic_consistency_and_initial_50pct_strength_reconciliation`.
5. **Clean-Reference Corpus & Rendered-Frequency Verification (`scripts/` & `spectracraft-mono/source-qualification/`)**:
   - `scripts/reacquire-clean-reference-corpus.py`, `scripts/characterize-clean-reference-corpus.py`, `scripts/verify-rendered-frequencies.py`, and `spectracraft-mono/source-qualification/clean-reference-manifest.json` (`37` `CC BY 4.0` studio fixtures across 5 datasets, SHA-256 `994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260`).

## 2. Executed Verification & Qualification Evidence

- **Core, Feature, Desktop & Mobile Rust Gates (`rustc 1.100.0`)**:
  - `spectracraft-mono`: `--lib` **`182/182 PASS`**, **16/16** integration suites **`79/79 PASS`** + `--ignored` Monniaux real archive **`1/1 PASS`**, `plugin-ffi` **`7/7 PASS`** + UI-free `cargo tree` **`PASS`**, `bench::tests` **`2/2 PASS`**, `loudness metrics::` **`3/3 PASS`**, `--no-default-features` Linux & `aarch64-linux-android` **`PASS`**, strict Clippy `-D warnings` **`PASS`**, `cargo fmt --check` **`PASS`**, fresh-process CLI `V04` source-free render **`PASS`**.
  - `apps/spectracraft-gpui`: **`19/19` tests `PASS`**, Linux `x86_64-unknown-linux-gnu` strict Clippy `-D warnings` **`PASS`**, Windows `x86_64-pc-windows-msvc` strict Clippy `-D warnings` **`PASS`**, `cargo fmt --check` **`PASS`**.
  - `src-tauri`: **`10/10` tests `PASS`**, strict Clippy `-D warnings` **`PASS`**, `cargo fmt --check` **`PASS`**.
- **Rendered-WAV Frequency Verification (`STAGE9_3_RENDERED_FREQUENCY_VERIFICATION.md`)**:
  - `bassoon_e4_mf` `+1199.25c (100% oct) -> -4.42c (0% oct, 100% cov)`; `piano_c2_isolated` `+1223.77c (52.6% oct) -> +25.14c (0% oct, 95% cov)`; `tuba_fs1_pp` `0% -> 88.9% cov (+13.89c, 0% oct)`; `contrabass_e1_mf` `4.9% -> 0.0% oct`; `violin_e6_mf` `1.6% -> 0.0% oct (100% cov)`; `pianotriad_e4_major_triad` `3/3` voices (`[+2.36c, -1.11c, +0.90c]`); `real_medley_solos_violin_track190` `2/2` double-stop voices (`638 Hz` `-0.21c`, `851 Hz` `-5.57c`, poly recall `1.000`); VocalSet `3/3` `0.00c` delta.
- **Independent `qualify-sources` (`A0` & `A1`, frozen `criteria.json`)**:
  - Canonical 22-case `manifest.json`: `pass=11, fail=2, blocked=0, not_run=9` in both `A0` and `A1` (`11/11` synthetic controls `PASS`; `11/11` real recordings `technical_status=PASS`; `2` `GuitarSet` polyphonic room-mic recordings `musical_status=FAIL`; `9` unannotated real recordings `musical_status=NOT RUN`). Note (`SC-EVIDENCE-01`): `docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256` (`76453626...`) and `checkpoints/checkpoint9-qualification-evidence-pack.tar.gz.sha256` (`2bbf1868...`) record the 121-file digests, while the original `checkpoint9-qualification-evidence-pack.tar.gz` bytes were removed with `evidence/` during GitHub preparation and are not claimed as recovered from checksums alone; non-WAV mismatch/contour tables were archived in `checkpoints/checkpoint9-stage6-independent-qualification.tar.gz` (`977571d4...`).
  - Supplemental 37-case `clean-reference-manifest.json` (`A0` & `A1` on `59acdba6`): `37` `technical_status=PASS`, **`12` `musical_status=PASS`**, **`22` `musical_status=FAIL`**, **`3` `musical_status=NOT RUN`** (the 3 unannotated VocalSet melodic/sustained fixtures without discrete `expected_events`), `37` `application_surface_status=PARTIAL`, and **`0` `overall_automated_status=PASS`** (`15` overall `NOT RUN` = `12` `musical_status=PASS` awaiting human listening + `3` `musical_status=NOT RUN`). Supplemental monophonic screening (`>=85%` voiced frames within `50c` and `>=70%` reference voicing coverage, which does not replace frozen `criteria.json`) measured `32/36` under Checkpoint8 and `35/36` under Checkpoint9 `59acdba6`.

## 3. Open Items (`SC-ACOUSTIC-01` Remains `In Progress` / `INCOMPLETE`)

1. **`SC-ACOUSTIC-01` & `V14` Musical Gates**: `22/37` clean-reference cases (bowed/decay onset-offset alignment under `±50ms` `criteria.json`) and `2/2` annotated `GuitarSet` polyphonic room-mic cases remain `FAIL`; `9` canonical real recordings lack note-level annotations (`NOT RUN`).
2. **External Host, CI & Human Gates**: Live GitHub Actions push re-run for the Windows MSVC Step 8 Clippy fix, upstream `craft-libs`/`zed` `unmaintained` dependency advisories (`cargo-deny` `exit 1`, `0` vulnerabilities), physical GPU/audio/dialog/mobile hardware (`V16`/`V17`), and `V18` human raw + gain-matched listening review remain `NOT RUN`.

---

## 4. Checkpoint 9 Continuation Update (`record_revision: 16` — `2026-12-05`)

- **Published Baseline Commit & Live CI Inspected**: `59acdba6bb51f5a8eac86723f30431b78b09bd95` (`GitHub Actions Run 47441837228`: `8/10` jobs `PASS`, `2/10` `FAIL` — `cargo-deny` upstream `unmaintained` advisories + `Sole Native GPUI Desktop (Windows x86_64)` test contention; serialized GPUI tests with `-- --test-threads=1` in `.github/workflows/desktop-ci.yml`).
- **Governance & Honest Reporting (`SC-EVIDENCE-01`)**:
  - Registered `SC-EVIDENCE-01` in `SPECTRACRAFT_BIBLE.md` (§00, §10) and `GEMINI.md` (Rule 8).
  - Replaced uniform `16/16 PASS` claims in `STAGE9_4_PIPELINE_REVALIDATION.md` with scope-accurate `PASS` / `PARTIAL` / `FAIL`.
- **Independent Evaluator `v2`, 4-Way Attribution & Untouched Holdout (`FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.md`, `CLEAN_REFERENCE_BOUNDARY_AND_PARTITION_AUDIT.md`)**:
  - `scripts/verify-rendered-frequencies.py` (`v1` + `v2` `40 ms`-hop blind multi-pitch harmonic-comb + smooth spectral-rolloff subtraction + WAV/PCM SHA-256 checks) verified by `scripts/test-independent-evaluators.py` (**`6/6 PASS`**).
  - 4-way attribution (`59acdba6` vs `rev 16` × `v1` vs `v2`, `A0` `PitchPlacementMode::Off`, `NoteConsistency` `false`, `0` manual patches):
    - `clean_pianotriad_e4_major_triad`: simultaneous 3-voice coverage improved **`62.90%` (`39/62`) -> `74.19%` (`46/62`)** (`+11.29%`, displacement MAE `2.27c -> 1.33c`).
    - `real_medley_solos_flute_track161`: `spectracraft-qa` `correct_reference_pitch_coverage` **`83.02% -> 95.28%`**, `contour_raw_octave_error_rate` **`5.79% -> 1.45%`**, `v1` within-50c **`75.00% -> 90.48%`**.
    - `clean_qm_piano_c4_isolated`: octave error **`1.33% -> 0.00%`**, `false_voicing_unvoiced_rate` **`30.50% -> 1.75%`**, `envelope_correlation` **`0.7653 -> 0.9112`**, `multi_pitch_offset_precision/recall` **`0.00 -> 1.00`**.
    - `clean_qm_piano_c5_isolated`: `pitched_precision` **`0.50 -> 1.00`**, `envelope_correlation` **`0.9411 -> 0.9975`**.
    - `clean_qm_piano_c2_isolated`: `envelope_correlation` **`0.5340 -> 0.8754`**.
    - `ctrl_percussion_vibraphone_pitched`: `envelope_correlation` **`0.9569 -> 0.9903`**, `correct_reference_pitch_coverage` **`98.51% -> 99.00%`**.
    - `real_medley_solos_violin_track190`: `spectracraft-qa` contour raw octave error reduced **`75.45% -> 65.09%`**, with explicit documented `v2` `[1.15..2.45s]` simultaneous dyad coverage tradeoff (`0.8710 -> 0.7097`).
  - Completely uninspected `CC BY 4.0` `untouched_holdout` (`6` recordings across `VocalSet::female2`, `VocalSet::male2`, `GuitarSet::Player_01` in `clean-reference-partitions-v1.1.json`): **`6/6` technical `PASS`**, `87.18%–100.0%` (`v1`) and `90.29%–100.0%` (`v2`) within-50c accuracy, and out-of-sample `envelope_correlation` gains on both `GuitarSet::Player_01` slices (`0.9250 -> 0.9655`, `0.9465 -> 0.9698`).
- **Rust Modules Changed & Verified (`rustc 1.100.0`)**:
  - `spectracraft-mono/src/reperform.rs`, `spectracraft-mono/src/metrics.rs`, `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` (**`19/19 PASS`**), `apps/spectracraft-gpui/src/inspector.rs`, `apps/spectracraft-gpui/src/app.rs` (revision-bound 6-stage `Meas -> Neutral -> Ctx -> Man -> Req -> Rendered pitch` lineage + `35%` `note_consistency_strength` preservation across `OFF -> ON` toggles, **`20/20` GPUI tests `PASS`**), `spectracraft-mono` `--lib` **`183/183 PASS`**, integration suites **`83/83 PASS`**, `plugin-ffi` **`7/7 PASS`**, `aarch64-linux-android` & `x86_64-pc-windows-msvc` cross-checks **`PASS`**, `src-tauri` tests & Clippy **`PASS`**, and `0` Clippy warnings across all 3 crates.
- **Git Handoff & Archive Provenance**: `checkpoints/checkpoint9-rev16-verified-handoff.tar.gz` (+ `.sha256`) and `docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256` (`a035ca14...`, `121` files) are committed in Git; multi-50MB WAV archives (`checkpoint9-rev16-qualification-evidence-pack.tar.gz` `9ad369c2...`, `checkpoint9-rev16-clean-and-holdout-rendered-evidence.tar.gz` `b848ae25...`, `reproduced-59acdba6-qualification-evidence-pack.tar.gz` `6a55f322...`) were clean-extraction-verified during the qualification run and are kept out of Git source commits per `.gitignore`.
- **Open Gates**: `SC-ACOUSTIC-01` (`In Progress` / `INCOMPLETE`), `V14` (`FAIL` on `2` GuitarSet JAMS cases & `22/37` clean onset/offset boundary cases under untouched `criteria.json`), live GitHub Actions Windows GPUI `--test-threads=1` re-run, `cargo-deny` upstream `unmaintained` advisories (`0` vulnerabilities), `V16`/`V17` physical hardware, and `V18` human listening remain open/`NOT RUN`.
