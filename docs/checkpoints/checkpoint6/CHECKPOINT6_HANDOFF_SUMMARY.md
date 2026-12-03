# SpectraCraft — Checkpoint6 Preservation and Verification Handoff (`record_revision: 12`)

## 1. Actual Recovered Source Identity & Final Revisions

All nine interrupted source-neutral modifications from December 3, 2026 survived intact in the recovered workspace and were preserved before compilation (`checkpoint6b`), verified and refined with one focused low-brass boundary edge-case fix (`checkpoint6c`), and reconciled into `record_revision: 12` (`checkpoint6`):

| File | Initial Recovered (`checkpoint6b`) SHA-256 | Final Verified (`checkpoint6`) SHA-256 | Status |
| --- | --- | --- | --- |
| `spectracraft-mono/src/reperform.rs` | `f9374725eb634b4200b3e18ab13d2084799198b52217d4110781688e7e32d41d` | `9421967cc7eb234e04c2052ec5de11a63468fca9453e9e1138856ae5d9ccf4c4` | Section 3 edge-case test + `mean_rate_cents_per_s` fix (`section3-reperform.patch`) |
| `spectracraft-mono/src/studio_catalog.rs` | `1191b6420d3d57d7bd0202e272c1796b24ba1dc5e7769f563a05feccd80c76b1` | `1191b6420d3d57d7bd0202e272c1796b24ba1dc5e7769f563a05feccd80c76b1` | Survived unchanged |
| `spectracraft-mono/src/app_session.rs` | `103e02a29464ccb43974f61bb2dc629e903223f4894bfa76a33dcb42fa32d121` | `103e02a29464ccb43974f61bb2dc629e903223f4894bfa76a33dcb42fa32d121` | Survived unchanged |
| `spectracraft-mono/src/qa.rs` | `188c36376e8d5425060ea59a5123707f4db57b7f1e3defbdfa72bfd51c4d31b2` | `188c36376e8d5425060ea59a5123707f4db57b7f1e3defbdfa72bfd51c4d31b2` | Survived unchanged |
| `spectracraft-mono/src/bin/spectracraft-qa.rs` | `f64b2b2d4dacfaf4d42705b2e6a2d6222e1a782531bdbe7ae0520b7657139889` | `f64b2b2d4dacfaf4d42705b2e6a2d6222e1a782531bdbe7ae0520b7657139889` | Survived unchanged |
| `spectracraft-mono/src/source_qualification.rs` | `50677c2d6ae9bd28e6a228b6e5e2e6a23805150c2aebf04551c817299c61a24d` | `50677c2d6ae9bd28e6a228b6e5e2e6a23805150c2aebf04551c817299c61a24d` | Survived unchanged |
| `spectracraft-mono/tests/app_session_jobs.rs` | `8b14966055fc9e3d5e1e0fb6bf644be32dcbcbd031059bc1e105dda4281c911c` | `8b14966055fc9e3d5e1e0fb6bf644be32dcbcbd031059bc1e105dda4281c911c` | Survived unchanged |
| `apps/spectracraft-gpui/src/inspector.rs` | `85df37f065092081fd9d531861c959158eb9b19a5072d4144e036091b4bc0092` | `85df37f065092081fd9d531861c959158eb9b19a5072d4144e036091b4bc0092` | Survived unchanged |
| `src-tauri/src/lib.rs` | `a04a3ba8971053985af28a83df451b797ea51a76196dda918ae899ab7a8c4652` | `a04a3ba8971053985af28a83df451b797ea51a76196dda918ae899ab7a8c4652` | Survived unchanged |
| `spectracraft-mono/SOURCE-SHA256.json` (`69/69`) | `4ab83fa15cd28bb26c0c7742af7cc49b940f9e536fb4469c188f64c236e5fa1d` | `fbb990fdde068328aad29f251e83fb4ce7bd1dd493a84b1c3b63868a46460868` | Updated for final `reperform.rs` |
| `spectracraft-mono/source-qualification/coverage-matrix.json` (`138` rows) | `d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6` | `d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6` | Regenerated & verified identical |
| `spectracraft-mono/source-qualification/manifest.json` (`v1.2.0`, 22 cases) | `3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd` | `3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd` | Verified unchanged |
| `spectracraft-mono/source-qualification/criteria.json` | `32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96` | `32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96` | Untouched |
| `Cargo.lock` | `abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc` | `abca9566ce4d851bec2ffeda31a88ff0ce11815d1b92fd0d4329e211f0b036cc` | Untouched |
| `src-tauri/Cargo.lock` | `95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558` | `95da492dace7d38c75a1aa75e086471df8bf61386b75913f8006f0e89af88558` | Untouched |

---

## 2. Accessible Checkpoint Archives (Non-Gitignored Workspace Paths)

Earlier checkpoints placed under `evidence/` or `*.log` were excluded by `.gitignore` (lines 29 & 36) and omitted by workspace snapshot exports. All Checkpoint6 archives and transcripts live in non-gitignored `checkpoints/` and `docs/checkpoints/checkpoint6/`:

- `checkpoints/checkpoint6b-recovered-source.tar.gz` — SHA-256 `03dc735ced1b5e27a2cfa03bd9018145b622104ca20e9c719149bd20f65b02a3` (pre-compilation recovered state, `270/270` files extraction-verified against `docs/checkpoints/checkpoint6/checkpoint6b-files.sha256`).
- `checkpoints/checkpoint6c-post-section3-engine.tar.gz` — SHA-256 `9461742d0f356152c2e490a8b0f48f8c500c18772abee32f8b42f1e1a218a44d` (post-Section-3 engine verification state, extraction-verified against `docs/checkpoints/checkpoint6/checkpoint6c-files.sha256`).
- `checkpoints/checkpoint6-verified-handoff.tar.gz` — Final verified handoff archive (`checkpoints/checkpoint6-verified-handoff.tar.gz.sha256` & `docs/checkpoints/checkpoint6/checkpoint6-final-files.sha256`).

---

## 3. Section 3 Engine Boundary Verification & Core Library Results

- Added `section3_wide_window_boundary_recovery_preserves_discontinuity_and_edge_cases` in `spectracraft-mono/src/reperform.rs` covering all 9 required edge cases on `winds___brass_bbb_tuba` (`BrassPitched`, `win = 1024 > 600`): (1) low-frequency sustained note, (2) 50 ms short pause, (3) closely spaced 25 ms gap & 0 ms legato unrelated notes, (4) -38 dBFS quiet fundamental, (5) overlapping release tail, (6) +200c continuous pitch bend, (7) 5.5 Hz ±35c vibrato, (8) unpitched broadband excitation, and (9) true silence.
- Diagnosed and fixed a real false-rejection edge case in `reperform::analyze_pitched_with_config` (`section3-reperform.patch`, SHA-256 `06a214bbd551e56444e3ac556667154e86509c20f1f868942947e39c08c11a44`): `max_rate_cents_per_s > 9000.0` when `mean_harm < 1.5` discarded an entire 350 ms (`70`-frame) sustained `36.71 Hz` tuba note whenever one boundary frame's 85 ms analysis window overlapped a closely spaced (`25 ms` gap) unrelated note (`51.91 Hz`). Replaced `max_rate_cents_per_s` with `mean_rate_cents_per_s`, preserving `analyze_guitar_cancellable` and `comb_share_at` untouched.
- Core unit tests (`cargo test --locked --offline -p spectracraft-mono --lib -j 1`): **`174 passed; 0 failed`** (`02b-mono-lib-full-174.txt`).
- Core Clippy & fmt (`cargo clippy --locked --offline -p spectracraft-mono --lib --bins --tests -j 1 -- -D warnings` + `cargo fmt --all --check`): **`PASS`** (`02c-mono-clippy-fmt.txt`).

---

## 4. Individual Integration-Test & Feature-Isolation Results (`CARGO_BUILD_JOBS=1`, `debug=0`)

Every integration test target was compiled and executed individually rather than via `cargo test --tests --no-run`:

| Log File | Target / Gate | Result |
| --- | --- | --- |
| `03-01-test-app_session_jobs.txt` | `--test app_session_jobs` | `7 passed; 0 failed` (`PASS`) |
| `03-02-test-native_audio_integration.txt` | `--test native_audio_integration` (default + `--features loudness`) | `7/7` + `7/7` (`PASS`) |
| `03-03-test-audit_recovery_regressions.txt` | `--test audit_recovery_regressions` | `11 passed; 0 failed` (`PASS`) |
| `03-04-test-attack_rates.txt` | `--test attack_rates` | `2 passed; 0 failed` (`PASS`) |
| `03-05-test-audio_engineering_suite.txt` | `--test audio_engineering_suite` | `8 passed; 0 failed` (`PASS`) |
| `03-06-test-boundaries.txt` | `--test boundaries` | `2 passed; 0 failed` (`PASS`) |
| `03-07-test-capture_tail.txt` | `--test capture_tail` | `1 passed; 0 failed` (`PASS`) |
| `03-08-test-cli.txt` | `--test cli` | `2 passed; 0 failed` (`PASS`) |
| `03-09-test-faint_ridges.txt` | `--test faint_ridges` | `1 passed; 0 failed` (`PASS`) |
| `03-10-test-gap_cli.txt` | `--test gap_cli` | `1 passed; 0 failed` (`PASS`) |
| `03-11-test-guitar_controls.txt` | `--test guitar_controls` | `12 passed; 0 failed` (`PASS`) |
| `03-12-test-reperform.txt` | `--test reperform` | `4 passed; 0 failed` (`PASS`) |
| `03-13-test-sample_rates.txt` | `--test sample_rates` | `2 passed; 0 failed` (`PASS`) |
| `03-14-test-solo_instrument_verification.txt` | `--test solo_instrument_verification` | `3 passed; 0 failed; 1 ignored` (`PASS`) |
| `03-15-test-technical_report_sweep.txt` | `--test technical_report_sweep` | `1 passed; 0 failed` (`PASS`) |
| `03-16-minimal-plugin-ffi-and-isolation.txt` | `--no-default-features` lib + `solo_instrument_verification` (`3/3`), `aarch64-linux-android` check, `plugin-ffi` (`7/7` + UI-free `cargo tree`), `bench::tests` (`2/2`), `loudness metrics::` (`3/3`) | **`PASS`** |
| `05b-solo-instrument-real-archive-ignored.txt` | `--test solo_instrument_verification -- --ignored` (`Slow_solo_20110108_ch0_mono.wav`) | `1 passed; 0 failed` (`PASS`) |

Total across all 15 integration test suites: **`64 passed; 0 failed` (`+ 1` real-archive ignored test executed separately: `1 passed; 0 failed`)**.

---

## 5. Final GPUI Desktop & Tauri Mobile Verification (Against Final `reperform.rs` `9421967cc7eb...`)

- **GPUI Desktop (`apps/spectracraft-gpui`)**:
  - `cargo check --locked --offline -p spectracraft-gpui -j 1` + workspace guardrail (`cargo tree --workspace -i gpui` empty): **`PASS`** (`04a-gpui-check-and-tree.txt`).
  - `cargo clippy --locked --offline -p spectracraft-gpui --all-targets -j 1 -- -D warnings` + `cargo fmt -p spectracraft-gpui -- --check`: **`PASS`** (`04b-gpui-clippy-fmt.txt`).
  - `cargo test --locked --offline -p spectracraft-gpui -j 1`: **`12 passed; 0 failed`** (`04c-gpui-tests.txt`).
  - `cargo build --locked --offline -p spectracraft-gpui -j 1`: **`PASS`** (`97 MiB` ELF binary, SHA-256 `6eadd278bcf9056e96ba39b2e78433ccfc4fbeaf21cd5438c5ebe20ff3e9e9f8`, `04d-gpui-native-build.txt`).
- **Tauri Mobile (`src-tauri`)**:
  - `cargo check --locked --offline --manifest-path src-tauri/Cargo.toml -j 1`: **`PASS`** (`04f-tauri-check.txt`).
  - `cargo clippy --locked --offline --manifest-path src-tauri/Cargo.toml --all-targets -j 1 -- -D warnings`: **`PASS`** (`04g-tauri-clippy.txt`).
  - `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml -j 1`: **`10 passed; 0 failed`** (`04h-tauri-tests.txt`).

---

## 6. Individual 22-Case Qualification Results & Checkpoint5 Comparison

Executed individually via `spectracraft-qa qualify-sources ... --case <ID>` (`05c-individual-22-case-qualification.txt`, per-case JSONs in `docs/checkpoints/checkpoint6/qualification-cases/01..22-*.json`, aggregated `qualification-report-v1.2.0.json` SHA-256 `3b31c04839ff63ac22317b99791cf27d724706ee44a1f2d5793ccc901f8ad49d`, comparison `checkpoint5-vs-checkpoint6-comparison.json` SHA-256 `d676acf1ac2daffdf8b9a5a5bc526df9a4d32bf2b5f16dfae57c3cc013763516`):

1. **Synthetic Engineering Controls (`11/11 PASS` — reported separately from real-recording qualification)**:
   - `ctrl_vocal_sustained_vowel`, `ctrl_guitar_plucked_arpeggio`, `ctrl_guitar_semitone_legato`, `ctrl_bass_low_register`, `ctrl_bowed_cello_sustained`, `ctrl_woodwind_flute_sustained`, `ctrl_woodwind_piccolo_high_register`, `ctrl_brass_tuba_low_register`, `ctrl_percussion_vibraphone_pitched`, `ctrl_unpitched_percussion_clicks`, `ctrl_true_silence`: all `11/11` `technical_status=PASS`, `musical_status=PASS` (`1.0` precision/recall/offset/frame_accuracy where applicable, `0.0` octave_error/false_voicing).
2. **Real-Recording Technical Qualification (`11/11 PASS`)**:
   - All 11 licensed real recordings (`real_monniaux_slow_solo_20110108`, `real_guitarset_04_jazz1_200_b_solo_mic`, `real_guitarset_00_bn1_129_eb_solo_mic`, `real_vocalset_male4_caro_straight`, `real_vocalset_male10_dona_vibrato`, `real_vocalset_female1_caro_vibrato`, `real_vocalset_female9_dona_straight`, `real_medley_solos_violin_track190`, `real_pamies_vila_cello_human_player`, `real_medley_solos_flute_track161`, `real_medley_solos_clarinet_track200`) passed publisher SHA-256 provenance (`asset_provenance_status=PASS`) and all technical safety/source-free/loudness gates (`technical_status=PASS`); non-guitar violin, cello, flute, and clarinet cases now execute source-family analyzers (`BowedHighPitched`, `BowedLowWidePitched`, `WoodwindFlutePitched`, `WoodwindReedPitched`) rather than `GuitarPitched`.
3. **Real-Recording Musical Qualification — Development Partition (`FAIL` where annotated / `NOT RUN` where unannotated)**:
   - `real_guitarset_04_jazz1_200_b_solo_mic` (`65` JAMS notes): **`musical_status=FAIL`** (`precision=0.8000`, `recall=0.9231`, `offset_precision=0.7467`, `offset_recall=0.8615`, `frame_accuracy=0.8730` [vs `0.8742` in `checkpoint5`], `octave_error=0.0`, `false_voicing_unvoiced=0.1023` [vs `0.1302` in `checkpoint5`]; `cue_packet_sha256=1ecf3395...`, `dry_output_sha256=b64d6c64...` identical to `checkpoint5`).
   - Unannotated development cases (`real_monniaux_slow_solo_20110108`, `real_vocalset_male4_caro_straight`, `real_vocalset_female1_caro_vibrato`, `real_medley_solos_violin_track190`, `real_medley_solos_flute_track161`): **`musical_status=NOT RUN`**.
4. **Real-Recording Musical Qualification — Independent Held-Out Validation Partition (`FAIL` where annotated / `NOT RUN` where unannotated)**:
   - `real_guitarset_00_bn1_129_eb_solo_mic` (`71` JAMS notes): **`musical_status=FAIL`** (`precision=0.6761` [vs `0.6667` in `checkpoint5`], `recall=0.6761`, `offset_precision=0.3944` [vs `0.3889`], `offset_recall=0.3944`, `frame_accuracy=0.5751` [vs `0.5784`], `octave_error=0.0433`, `false_voicing_unvoiced=0.2361` [vs `0.2500`]) due to polyphonic double-stops/chords and open-string sympathetic resonance.
   - Unannotated validation cases (`real_vocalset_male10_dona_vibrato`, `real_vocalset_female9_dona_straight`, `real_pamies_vila_cello_human_player`, `real_medley_solos_clarinet_track200`): **`musical_status=NOT RUN`**.
5. **Human Listening Approval (`V18`) & Non-CLI Surfaces**:
   - `human_review_status`: **`NOT RUN`** across all 22 cases.
   - `application_surface_status`: **`PARTIAL`** (`cli=PASS`, `desktop_gpui=NOT RUN`, `tauri_packaged=NOT RUN`).

---

## 7. Remaining Failures, Interruptions & Platform Limitations

- **`FAIL` — Real-Recording Musical Acceptance (`V14`)**: GuitarSet development (`04_Jazz1-200-B_solo_mic`) and held-out validation (`00_BN1-129-Eb_solo_mic`) remain `musical_status=FAIL` under untouched `criteria.json`.
- **`FAIL` — Full Upstream `cargo-deny` Audit**: Transitive `unmaintained` upstream advisories under pinned GPUI/Tauri graphs remain `FAIL` without narrow policy exceptions (`Cargo.lock` and `src-tauri/Cargo.lock` untouched).
- **`INTERRUPTED` (Historical Only)**: The earlier broad `cargo test --locked -p spectracraft-mono --tests --no-run` stopped when the previous container lost filesystem access; superseded here by `15/15` individual integration-target runs (`64/64 PASS` + `1/1` real-archive ignored `PASS`) under `CARGO_BUILD_JOBS=1` and `debug=0`.
- **`NOT RUN` — Unannotated Real Musical Scoring & Missing Families**: 9/11 real recordings lack independent note/F0 ground-truth sidecars (`musical_status=NOT RUN`); licensed real brass, keyboard, pitched-percussion, and unpitched-percussion recordings remain `NOT RUN`.
- **`NOT RUN` — Interactive GPU Display, Physical Audio Hardware, Multi-OS & Mobile Device Gates**: Headless Linux container lacks Wayland/X11/Vulkan GPU display, physical ALSA/PipeWire audio hardware, Windows/macOS runners, Android SDK/NDK/iOS devices (`V16`), and human listening approval (`V18`).

---

## 8. Exact Continuation Point (Following Established Architecture Order)

Resume from `checkpoints/checkpoint6-verified-handoff.tar.gz` (`record_revision: 12`, `SOURCE-SHA256.json` `fbb990fdde068328aad29f251e83fb4ce7bd1dd493a84b1c3b63868a46460868`) in strict order:
1. **Acoustic analysis**: Add open-string sympathetic-decay suppression and polyphonic/chord salience rejection (or explicit polyphonic refusal/flagging) on `GuitarSet` development (`04_Jazz1-200-B_solo_mic`), plus independent F0/note ground-truth sidecars for real solo voice, bowed strings, and woodwinds.
2. **Musical interpretation**: Refine note-offset sustain gating against sympathetic resonance without tuning on the held-out validation partition (`00_BN1-129-Eb_solo_mic`).
3. **Physical reconstruction**: Implement dedicated P4 continuous-excitation/resonator synthesis models for bowed strings, woodwinds/brass, keyboards, and pitched percussion (`SC-SRC-02` zero-PCM-leakage preserved).
4. **Comparison and user-controlled refinement**: Implement the separately tracked GPUI editing-workspace expansion (simultaneous Original/After views, cascading menus, manual note/pitch refinement, and UI capability audit) on top of the verified 15-capability `AppSession` contract.
5. **Independent verification**: Re-evaluate held-out `00_BN1-129-Eb_solo_mic` and newly annotated real corpora across CLI, interactive GPUI desktop, and physical audio hardware, followed by `V18` human listening review.
