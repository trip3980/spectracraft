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
  - Canonical 22-case `manifest.json`: `pass=11, fail=2, blocked=0, not_run=9` in both `A0` and `A1` (`11/11` synthetic controls `PASS`; `11/11` real recordings `technical_status=PASS`; `2` `GuitarSet` polyphonic room-mic recordings `musical_status=FAIL`; `9` unannotated real recordings `musical_status=NOT RUN`; `121/121` files verified in `docs/checkpoints/checkpoint9/qualification-evidence-pack-files.sha256` `76453626...` and `checkpoints/checkpoint9-qualification-evidence-pack.tar.gz.sha256` `2bbf1868bc52f0e93e1f3f3296e316d1975727fd2fca2f012c630dfc27966ea9`, with non-WAV mismatch/contour tables archived in `checkpoints/checkpoint9-stage6-independent-qualification.tar.gz` `977571d4...`).
  - Supplemental 37-case `clean-reference-manifest.json`: `fail_count` improved `25 -> 22` (`not_run=15` passing all automated technical + musical gates awaiting human listening; `22` cases still fail strict `±50ms` event onset/offset tolerances on gradual bow attacks, long room decays, or `-54 dBFS` `pp` monophonic scorer sensitivity).

## 3. Open Items (`SC-ACOUSTIC-01` Remains `In Progress` / `INCOMPLETE`)

1. **`SC-ACOUSTIC-01` & `V14` Musical Gates**: `22/37` clean-reference cases (bowed/decay onset-offset alignment under `±50ms` `criteria.json`) and `2/2` annotated `GuitarSet` polyphonic room-mic cases remain `FAIL`; `9` canonical real recordings lack note-level annotations (`NOT RUN`).
2. **External Host, CI & Human Gates**: Live GitHub Actions push re-run for the Windows MSVC Step 8 Clippy fix, upstream `craft-libs`/`zed` `unmaintained` dependency advisories (`cargo-deny` `exit 1`, `0` vulnerabilities), physical GPU/audio/dialog/mobile hardware (`V16`/`V17`), and `V18` human raw + gain-matched listening review remain `NOT RUN`.
