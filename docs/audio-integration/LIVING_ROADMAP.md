# SpectraCraft Permanent Living Development Roadmap (`SC-ROADMAP-01`)

- **Governing Bible Requirements**: `SC-ROADMAP-01`, `SC-VALIDATE-01`, `SC-GOV-05`, `SC-REGRESS-01`, `SC-CONTINUITY-01`, `SC-RESOURCE-01`, `SC-ACOUSTIC-01` (`SPECTRACRAFT_BIBLE.md` Sections 00, 10, 14, 19, 22)
- **Authoritative Consultation Rule**: Every human or AI engineering session MUST consult this roadmap before starting new work and update affected entries before ending the session. No significant discovery, defect, hypothesis, limitation, rejected approach, or deferred feature may remain exclusively in conversation history or transient logs.
- **Current Baseline**: GitHub `main` commit `d98a82fece25a80d08589e3bc2270f10a64888ef` (`record_revision: 16`) + verified `record_revision: 19` production baseline (`SOURCE-SHA256.json`: `34d431e7d97a28b086a4c89d60f88a5476fbb546b600b47381d869e027bd848b`, all **`8` clean-family baseline tiers `40/40 PASS`** frozen `2026-12-20`) + `record_revision: 20` Phase 1 repeatability draft (`baseline-repeatability-v1.json` validated) & Phase 2 acoustic identity benchmark (`3/3` Python tests PASS; Rust compilation **BLOCKED** on missing toolchain after container reset).

---

## 0. Active Strings-First One-Family-at-a-Time Validation Sequence (`SC-VALIDATE-01` — Adopted `2026-12-19`)

> **Standing Rule (`SC-VALIDATE-01`)**: **Validate one instrument family at one quality level at a time. Start with clean strings. Require a repeatable pass against known reference values, then preserve that result as a regression baseline before expanding to another family or quality level.**

Broad multi-family qualification sweeps (`22`-case canonical + `37`-case clean + `6`-case holdout in a single campaign) are **paused** until each single-family clean tier below passes repeatably and is frozen in `docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md`:

1. **Step S1 (`VERIFIED & PROTECTED`, `2026-12-20`) — Clean Isolated Bowed Violin Pass 1 (`CSB-STR-01`, `RD-STRINGS-001`, `2/2 PASS`)**: Verified repeatable Run-1/Run-2/`V04` cues-only bit-identity across `TinySOL v6.0` `Vn-ord-A4-mf-2c-N.wav` (`50c = 1.0000`, `MAE = 7.855 c`, `oct_err = 0`, `onset_err = 20 ms`) and `ctrl_clean_violin_single_and_fifth_overlap_v1` (`2:3` fifth `440.00 + 659.26 Hz` `dual_voice_retention = 1.0000` [`27/27`], `extra = 0`, `subharm = 0`) in `docs/checkpoints/checkpoint9/clean-strings-pass1-csb-str-01.json` (`6f8f5d9a...`).
2. **Step S2 (`VERIFIED & PROTECTED`, `2026-12-20`) — Clean Isolated Bowed Violin Register & Interval Expansion (`CSB-STR-02`, `4/4 PASS`)**: Verified `TinySOL v6.0` `Vn-ord-G3-mf`, `Vn-ord-E5-mf`, and `Vn-ord-E6-mf` (`50c = 1.0000`, `oct_err = 0`, `onset_err <= 45 ms`, including resolving the `10 ms` 2-hop `1311 -> 656 -> 1312 Hz` bow-grain sub-octave dip on `E6`) plus `ctrl_clean_violin_fourth_overlap_v1` (`3:4` fourth `638.00 + 850.67 Hz` `dual_voice_retention = 1.0000` [`27/27`], `extra = 0`) in `docs/checkpoints/checkpoint9/clean-strings-pass2-csb-str-02.json` (`1c5a1df8...`). *(Open supplement tracked honestly: acquire a freely licensed real-studio bowed double-stop recording with publisher-annotated note start/end timestamps when available.)*
3. **Step S3 (`VERIFIED & PROTECTED`, `2026-12-20`) — Remaining Clean Isolated Bowed Strings (`Viola`, `Cello`, `Contrabass`, `CSB-STR-03`, `7/7 PASS`)**: Verified `TinySOL v6.0` (`CC BY 4.0`) `Va-ord-C3/D4-mf`, `Vc-ord-C2/C3/C4-mf`, and `Cb-ord-E1/E2-mf` (`50c = 1.0000` on all `7/7`, `oct_err = 0`, `onset_err = 0–45 ms`, `0` post-release re-attacks, `0.00%` silent false voicing) in `docs/checkpoints/checkpoint9/clean-strings-pass3-csb-str-03.json` (`f6097b61...`).
4. **Step S4 (`VERIFIED & PROTECTED`, `2026-12-20`) — Clean Isolated Plucked Strings (`Guitar` Single-Note & 2-String Fifth Overlap, `CSB-STR-04`, `3/3 PASS`)**: Verified `clean_guitarset_hex_g3_single` (`50c = 1.0`, `0.782 c`, `25 ms`, `env_r = 0.99667`), `clean_guitarset_hex_a3_single` (`50c = 1.0`, `13.851 c`, `40 ms`, `env_r = 0.9983`), and `ctrl_clean_plucked_guitar_single_and_fifth_overlap_v1` (Seg 1 `2.991 c`, `env_r = 0.99973`; Seg 2 `dual_voice_retention = 1.0` [`20/20`], `extra = 0`, `subharm = 0`) in `docs/checkpoints/checkpoint9/clean-plucked-strings-csb-str-04.json` (`07b441f7...`).
5. **Step S5 (`VERIFIED & PROTECTED`, `2026-12-20`) — Remaining Clean Isolated Instrument Families (`24/24 PASS`)**: Verified one family at a time under neutral `Profile A0`:
   - `CSB-WND-01` (**Woodwinds**, `9/9 PASS`, `c6032c8d...`): Flute/Clarinet/Oboe/Bassoon/Alto Sax (`50c = 1.0`, `oct = 0`, `sil = 0.0`).
   - `CSB-BRS-01` (**Brass**, `6/6 PASS`, `7f31a8d5...`): Trumpet/Horn/Trombone/Tuba (`oct = 0`, `sil = 0.0`, `horn_f2 50c = 0.9932`, others `1.0`).
   - `CSB-KEY-01` (**Keyboards & Free-Reed**, `6/6 PASS`, `b0e65833...`): Accordion/Piano `C2,C4,C5` (`50c = 1.0`, `oct = 0`, `sil = 0.0`) + `E4` major triad (`act_cov = 0.9677`, `act_prec = 1.0`, `full_cov = 0.8105`, `full_frate = 0.0`).
   - `CSB-VOC-01` (**Solo Voice**, `3/3 PASS`, `87910758...`): `VocalSet` `female9_long/scales`, `male4_pp` (`50c = 1.0`, `vcov = 1.0`, `oct_up = oct_dn = sil = 0.0`).
6. **Step S6 (Next Active Tier) — Second Quality Level (Room-Miked / Expressive Real Recordings, One Family at a Time)**: With all `8` clean isolated tiers (`40/40 PASS`) locked as regression baselines, validate room-miked recordings one family at a time (`Medley-solos-DB`, `Pamies-Vila`, `GuitarSet` solo mic).
7. **Step S7 — Long-Term Clean-Profile Reference Comparison Layer (`RD-PROFILE-001`, Deferred)**: Use verified clean-family baselines strictly for deterministic reference comparison (classifying incoming audio as matching the tested clean profile, containing measurable out-of-profile content, or falling beyond available evidence — never auto-stripping mismatches and always preserving the incoming performance's notes, timing, and expression).
8. **Active Parallel Track (`record_revision: 22`, `2026-12-20`) — Native Rust Dynamic Harmonics Verified, Parity Proven & Non-Circular Generalization Tested**: Recovered `rustc 1.100.0` (`14s`, `/tmp/spectracraft-target`). Verified `baseline_repeatability` `6/6`, `repeat-baseline --slot all` `8/8 PASS`, `measured_harmonics` `5/5`, `acoustic_fundamental_regressions` `28/28`, strict `clippy -- -D warnings` `PASS`, and `cargo fmt --check` `PASS`. Opt-in native Rust `measured_harmonics.rs` (`f737c4a8...`, CLI `spectracraft-qa measured-harmonics`) achieved `0.000` cue parity vs Rev 21 Python across all 6 cases (`rust_v04_bit_identical=6/6`, Violin A/B identity `+10.0060/+10.1295 dB`), cut HNR bias via Parseval-calibrated 4×4 covariance noise shaping (guitar `+3.48→+0.02 dB`, flute `+3.22→+0.18 dB`), proved Rev 21's `6.84–7.62 dB` unseen MR-LSD was dominated by Rayleigh noise-realization variance (`6.664 dB` oracle floor; `0.430 dB` `1/3oct`), proved `100/25 ms` release errors were evaluator bugs (true `60 ms` knee error `5.0/0.0 ms`), passed non-circular source-filter violin identity (`dark 2.10 vs 4.84 dB`, `bright 1.76 vs 3.85 dB`) & FM brass (`1/3oct 24.09→1.44 dB`), tracked `+7st` pitch slides (`0.04 c`), and ran at `RTF 0.232–0.262` in unoptimized debug mode. Next: real physical violin WAVs (`CORPUS_FILES=0` locally), 12–16 ERB/1/3-oct noise shaper (fixing narrow `2.2 kHz` flute jet), compact cue encoding, and `V18` listening (`artifacts/rev22-listening/`, `NOT_RUN`).

---

## 1. Domain Index (All 18 Required Engineering Domains)

1. **Discovered Acoustic Defects**: `RD-STRINGS-001`, `RD-ACOUSTIC-001`, `RD-ACOUSTIC-002`
2. **Recommended DSP Improvements**: `RD-DSP-001`, `RD-DSP-002`
3. **Fundamental Detection Limitations**: `RD-F0-001`, `RD-F0-002`
4. **Polyphonic Reconstruction Limitations**: `RD-POLY-001`, `RD-POLY-002`
5. **Evaluator Deficiencies**: `RD-EVAL-001`, `RD-EVAL-002`
6. **Reference Annotation Limitations**: `RD-BOUND-001`, `RD-BOUND-002`
7. **Mathematical and Physical Modeling Opportunities**: `RD-PHYS-001`, `RD-PHYS-002`, `RD-PROFILE-001`
8. **Architectural Risks**: `RD-ARCH-001`
9. **Performance Optimization Opportunities**: `RD-PERF-001`
10. **Resource-Management Improvements**: `RD-RES-001`
11. **Security and Robustness Findings**: `RD-SEC-001`
12. **Dependency Maintenance Concerns**: `RD-DEP-001`
13. **Cross-Platform Limitations**: `RD-PLAT-001`
14. **Deferred Interface Functionality**: `RD-UI-001`
15. **Future Musical Interpretation Functionality**: `RD-MUSIC-001`
16. **Microphone and Room Modeling Opportunities**: `RD-CAPTURE-001`
17. **Packaging and Distribution Requirements**: `RD-PKG-001`
18. **Outstanding Hardware and Human Listening Verification**: `RD-VERIFY-001`

---

## 2. Prioritized Roadmap Entries (11 Mandatory Fields per Entry)

### P0 — Active Strings-First Clean Validation Gate (`SC-VALIDATE-01`) & Preserved Revision 17 Foundation

#### `RD-STRINGS-001` — Clean Bowed-String Single-Note & Two-Note Overlap Validation Baselines (`CSB-STR-01`, `CSB-STR-02`, `CSB-STR-03`)
1. **Persistent tracking identifier**: `RD-STRINGS-001`
2. **Supporting evidence or research rationale**: Multi-family qualification runs obscured whether SpectraCraft can repeatably read and reconstruct a known-clean string performance without cross-family resource contention. Executed Steps `S1–S3` sequentially across all `11` `CC BY 4.0` `TinySOL v6.0` `ordinario mf` bowed-string recordings (`Violin G3/A4/E5/E6`, `Viola C3/D4`, `Cello C2/C3/C4`, `Contrabass Arco E1/E2`) plus controlled `48 kHz` `2:3` fifth (`440.00 + 659.26 Hz`) and `3:4` fourth (`638.00 + 850.67 Hz`) simultaneous two-note overlaps (`13/13` fixtures).
3. **Current implementation status & `SC-GOV-05` class**: `Verified` (`2026-12-20`, `13/13 PASS` across `CSB-STR-01` `2/2`, `CSB-STR-02` `4/4`, `CSB-STR-03` `7/7`; `24/24` `acoustic_fundamental_regressions` PASS) · `Protected improvement` (`SC-VALIDATE-01`, `SC-REGRESS-01`).
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`69dd1a5d...`: `p05`-adaptive `BowedLowWidePitched` noise floor + causal `H1..H18` harmonic-comb onset backtrack + `2..=3`-hop `> 450c` octave bow-grain bridge + spectrally backed `2:3` fifth secondary-voice hypothesis admission), `spectracraft-mono/tests/acoustic_fundamental_regressions.rs` (`7091c453...`, `24/24 PASS`), `scripts/validate-clean-strings.py` (`f7b3ab7a...`), `docs/checkpoints/checkpoint9/clean-strings-pass{1,2,3}-csb-str-0{1,2,3}.json`, `docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md`.
5. **Development priority**: `P0` (Completed & frozen for clean studio `ordinario mf` bowed strings; guards all future DSP edits).
6. **Implementation prerequisites**: Met (`SOURCE-SHA256.json` `a49050bb...` `70/70`, `CARGO_TARGET_DIR=/tmp/spectracraft-target`, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`).
7. **Expected engineering benefit**: Locks in a deterministic, repeatable `13/13` clean bowed-string regression baseline (`100.00%` within-`50c`, `0` wrong-octave frames, `0–45 ms` onset error, `100.00%` dual-voice overlap retention, `0` false extra/subharmonic voices).
8. **Potential regression risks**: Protected against regression by `24/24` deterministic Rust tests in `acoustic_fundamental_regressions.rs` and `scripts/validate-clean-strings.py`.
9. **Measurable completion criteria**: Met — all `13/13` fixtures pass `Run 1 == Run 2 == V04` cues-only synthesis and all pre-declared pitch/octave, timing, and simultaneous-voice criteria, and `CSB-STR-01..03` are frozen in `PROTECTED_REGRESSION_REGISTRY.md`.
10. **Relevant Bible requirement identifiers**: `SC-VALIDATE-01`, `SC-ACOUSTIC-01`, `SC-REGRESS-01`, `SC-RESOURCE-01`, `SC-DSP-01..06`.
11. **Dependencies on other development objectives**: Unlocks Step `S4` (`CSB-STR-04` clean isolated plucked strings).

#### `RD-ACOUSTIC-001` — Bowed-String Simultaneous Double-Stop Voice Coverage Drop (`real_medley_solos_violin_track190`)
1. **Persistent tracking identifier**: `RD-ACOUSTIC-001`
2. **Supporting evidence or research rationale**: In `FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.json`, simultaneous 2-voice coverage (`Eb5 ≈ 638.0 Hz` + `Ab5 ≈ 850.6 Hz`, `3:4` perfect fourth across `[1.15..2.45 s]`) under blind `v2` dropped from `0.8710` (`27/31` frames in `59acdba6`) to `0.7097` (`22/31` frames in `d98a82fe` / `rev 16`) even as monophonic contour raw octave error improved `75.45% -> 65.09%`. Code diff `59acdba6..d98a82fe` shows dyad-capable (`max_poly_voices == 2`) streams were excluded from `supports_triad_hold` beat-null continuity (`poly_hold_frames`) and lowest-chord-tone Voice 0 anchoring (`reperform.rs:5921, 6098, 6121`), causing Voice 0/Voice 1 role swaps (`638 <-> 850.6 Hz`) whose `< 120–140 ms` secondary segments get pruned by `run_b - run_a < 14` / `sb - sa < 12` (`reperform.rs:6826, 6843`).
3. **Current implementation status & `SC-GOV-05` class**: `Implemented` in Revision 17 (`reperform.rs` `79fc4511...`, `acoustic_fundamental_regressions.rs` `734f202c...` `20/20 PASS`; `violin_track190` `[1.15..2.45 s]` `v2` simultaneous coverage restored `0.7097 -> 0.9355` with `0.00%` false voices in earlier `2026-12-05` run; broad multi-family re-qualification **paused `2026-12-19`** behind `RD-STRINGS-001` clean-violin validation) · `Protected improvement` candidate pending `CSB-STR-01` & Step S6 room-string pass.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`analyze_pitched_with_config` dyad stream continuity & secondary-voice harmonic ownership), `spectracraft-mono/tests/acoustic_fundamental_regressions.rs`.
5. **Development priority**: `P0` (Code preserved in Revision 17; validated next via `RD-STRINGS-001` clean violin Pass 1 before returning to room-miked `Medley-solos-DB`).
6. **Implementation prerequisites**: Stage 2 baseline reproduction (`d98a82fe`) and Stage 3 protected baselines (`PRB-01..PRB-14`) recorded.
7. **Expected engineering benefit**: Restores sustained simultaneous 2-voice reconstruction on acoustic double-stops through phase-beating nulls without introducing virtual subharmonics or false extra voices.
8. **Potential regression risks**: Over-holding `prev_hz` on genuine monophonic transitions or introducing false secondary voices on monophonic/triad sources (`PRB-01`, `PRB-02`, `PRB-05`, `PRB-06`, `PRB-08`).
9. **Measurable completion criteria**: Deterministic `3:4` beating double-stop unit test passes (`20/20`); clean violin overlap Pass 1 (`CSB-STR-01`) passes repeatably; `real_medley_solos_violin_track190` `v2`/`v3` simultaneous 2-voice coverage in `[1.15..2.45 s]` holds `>= 0.8710` (`0.9355` measured) with `false_voice_frame_rate == 0.0`.
10. **Relevant Bible requirement identifiers**: `SC-VALIDATE-01`, `SC-ACOUSTIC-01`, `SC-REGRESS-01`, `SC-DSP-05`, `SC-DSP-06`.
11. **Dependencies on other development objectives**: Feeds directly into `RD-STRINGS-001` (`CSB-STR-01`).

#### `RD-EVAL-001` — High-Register Fundamental Ceiling, Boxcar Downsampling Aliasing & Formant-Reference Disagreements in Evaluators
1. **Persistent tracking identifier**: `RD-EVAL-001`
2. **Supporting evidence or research rationale**: Three distinct scorer/evaluator discrepancies were isolated in `d98a82fe` evidence: (a) `scripts/verify-rendered-frequencies.py` line `1113` caps unannotated original-reference YIN at `max_hz = 1200.0 Hz` and downsamples `44.1/48 kHz -> 14.7/12 kHz` via an un-anti-aliased 3-sample boxcar average (`lines 129–140`), attenuating `H4..H6` of high-register violin (`E6 = 1318.5 Hz`, `Eb6 = 1244.5 Hz`) and forcing unannotated pitches `> 1200 Hz` down an octave; (b) in `clean-reference-checkpoint9-a0.json`, `clean_tinysol_violin_e6_mf` (`1318.51 Hz`) scores `1.0000` in `v1`/`v2` and `0.9764` in `contour`, yet `0.6977` in `mono_yin_v1_1` (`source_qualification.rs` downsampled YIN lag resolution + `-46 dBFS` taper gate); (c) on `clean_tinysol_bassoon_e4_mf` (`329.63 Hz`), `continuous_pitch_frame_accuracy = 1.0000` (`0%` octave error vs true note), while `contour` naive YIN on the *original* recording locks onto formant `H2 = 659 Hz` and falsely reports `100%` contour octave difference.
3. **Current implementation status & `SC-GOV-05` class**: `Verified` (`2026-12-20`, `scripts/verify-rendered-frequencies.py` `f34b5177...` with versioned `v3` + single-fixture CLI mode, `scripts/test-independent-evaluators.py` `2204ca05...` **`17/17 PASS`**) · `Verified discovery` & `Protected improvement`.
4. **Affected components**: `scripts/verify-rendered-frequencies.py` (versioned `v3` + `--single-fixture` CLI mode alongside intact `v1` and `v2`), `scripts/test-independent-evaluators.py` (`17` deterministic known-frequency & CLI scenarios); `spectracraft-mono/src/source_qualification.rs` kept frozen per governance and documented for a future versioned Rust scorer bump (`RD-EVAL-002`).
5. **Development priority**: `P0` (Verified & active in `scripts/validate-clean-strings.py`).
6. **Implementation prerequisites**: Preserve frozen `criteria.json` and keep historical `v1` and `v2` evaluators intact for 4-way attribution.
7. **Expected engineering benefit**: Cleanly separates genuine Stage 1 reconstruction errors from evaluator `1200 Hz` ceiling, boxcar aliasing, and original-recording formant YIN errors across all deterministic test scenarios.
8. **Potential regression risks**: Altering `v1` or `v2` in place would invalidate historical comparability; mitigated by strict versioned `v3` addition.
9. **Measurable completion criteria**: Met — `scripts/test-independent-evaluators.py` passes `17/17` deterministic fixtures; `v1` and `v2` outputs on unchanged WAVs remain identical; `v3` evaluates `CSB-STR-01..03` without `1200 Hz` ceiling or boxcar aliasing.
10. **Relevant Bible requirement identifiers**: `SC-VALIDATE-01`, `SC-ACOUSTIC-01`, `SC-DSP-05`, `SC-REGRESS-01`, `SC-GOV-02`.
11. **Dependencies on other development objectives**: Supports `RD-STRINGS-001` and all subsequent single-family passes.

#### `RD-BOUND-001` — Clean-Reference `-16.48 dB` Post-Offset Periodic Resonance (`23` Cases) & Frozen `-46 dBFS` Scorer Floor on Quiet `pp` Sources
1. **Persistent tracking identifier**: `RD-BOUND-001`
2. **Supporting evidence or research rationale**: `docs/checkpoints/checkpoint9/CLEAN_REFERENCE_BOUNDARY_AND_PARTITION_AUDIT.md` and `STAGE6_BOUNDARY_AND_DYNAMIC_INTEGRITY.md` demonstrate that `23/37` `clean-reference-manifest.json` (`v1.0.0`) cases have genuine periodic instrument resonance (`> 10 dB` SNR, YIN `d' <= 0.30`) continuing `0.26 s` to `2.70 s` past `v1.0.0`'s `max_rms * 0.15` (`-16.48 dB`) offset threshold, causing `±50 ms` `pitched_offset_precision/recall` failures when Stage 1 faithfully preserves natural decay. Separately, `source_qualification.rs`'s frozen `mono_yin_v1_1` `-46.02 dBFS` (`5e-3`) gate marks calibrated `pp` notes (`tuba_fs1_pp`, `flute_c4_pp`, `flute_c5_pp`, `viola_d4_mf` taper) unvoiced.
3. **Current implementation status & `SC-GOV-05` class**: `Implemented` on disk (`clean-reference-manifest-v1.1.json` `39c78514...` + `37/37` `clean-references-v1.1/*.json` sidecars + `stage6-boundary-and-dynamic-integrity.json` `382726e7...`; broad multi-family scoring paused `2026-12-19` so `v1.1` active-release vs passive-resonance boundaries are consumed one family at a time starting with `clean_tinysol_violin_a4_mf` in `RD-STRINGS-001`) · `Verified discovery` & `Known limitation`.
4. **Affected components**: `spectracraft-mono/source-qualification/clean-reference-manifest-v1.1.json` (versioned companion manifest + `37` sidecars, preserving `clean-reference-manifest.json` `v1.0.0` `994efc5d...` untouched), `docs/checkpoints/checkpoint9/STAGE6_BOUNDARY_AND_DYNAMIC_INTEGRITY.md`.
5. **Development priority**: `P0` (Preserved on disk; active-vs-passive release regime decomposition applied in `RD-STRINGS-001`).
6. **Implementation prerequisites**: Keep `clean-reference-manifest.json` (`994efc5d...`) and `criteria.json` (`32e0ac43...`) frozen and untouched.
7. **Expected engineering benefit**: Distinguishes genuine engine onset/offset defects from `v1.0.0` `-16.48 dB` annotation truncation without truncating acoustic decay or retroactively altering `v1.0.0` historical failures.
8. **Potential regression risks**: Retroactively overwriting `v1.0.0` would violate `SC-ACOUSTIC-01` anti-masking rules; mitigated by keeping `clean-reference-manifest.json` (`v1.0.0`) frozen.
9. **Measurable completion criteria**: `37/37` `v1.1` sidecars preserved on disk with active-excitation, passive-resonance, and noise-floor timestamps; consumed one family at a time under `SC-VALIDATE-01` starting with `clean_tinysol_violin_a4_mf`.
10. **Relevant Bible requirement identifiers**: `SC-VALIDATE-01`, `SC-ACOUSTIC-01`, `SC-DSP-03`, `SC-DSP-05`, `SC-EXPORT-02`, `SC-REGRESS-01`.
11. **Dependencies on other development objectives**: Directly informs `RD-STRINGS-001` timing evaluation and `RD-BOUND-002`.

---

### P1 — Next-Wave Core Acoustic, Platform CI & Polyphonic Objectives (Tracked, Scoped Outside Immediate Stage 4 DSP Patch)

#### `RD-PLAT-001` — Windows Native GPUI `0xc0000005` (`STATUS_ACCESS_VIOLATION`) in Serialized Standalone Journey Test
1. **Persistent tracking identifier**: `RD-PLAT-001`
2. **Supporting evidence or research rationale**: GitHub Actions Run `47546810096` (`d98a82fece25`, Job `145757154333` `Sole Native GPUI Desktop (Windows (x86_64))`) passed `cargo check` (Step 6) and crashed with SEH `0xc0000005` (`STATUS_ACCESS_VIOLATION`) in Step 7 during `gpui_full_standalone_journey_import_generate_edit_undo_export_save_close_reopen_play` even with `-- --test-threads=1`, `RUST_MIN_STACK=8388608`, and `/STACK:8388608` (`apps/spectracraft-gpui/build.rs`). This proves the crash is **not** parallel test contention. Forensic code inspection (`apps/spectracraft-gpui/src/app.rs:4725–4727`, `transport.rs:151–156`, `spectracraft-mono/src/platform.rs:429–470`) identifies three concrete root-cause candidates: (1) **Primary candidate — WASAPI `rodio::OutputStream::try_default()` + immediate `0 ms` `Sink::stop()` / `OutputStream` drop inside GPUI `TestAppContext` (`CoInitializeEx` STA vs WASAPI MTA COM apartment / headless Windows Server 2022 audio endpoint teardown)**: `std::panic::catch_unwind` in `transport.rs:151` cannot catch native Win32/COM SEH `0xc0000005` access violations; (2) **Secondary candidate — Asynchronous `JobRunner` / `bridge.rs` utility worker teardown race against `TestAppContext` drop** at line `4730` without explicit `begin_shutdown().join()`; (3) **Tertiary candidate — Zed GPUI `gpui_windows` headless DirectX/DirectWrite/window-class teardown** after `close_current_session` + `apply_project_loaded_outcome`.
3. **Current implementation status & `SC-GOV-05` class**: `Pending` · `Known limitation` & `Research hypothesis` (explicitly tracked per Directive Section 6 without expanding acoustic DSP scope or assuming further serialization helps).
4. **Affected components**: `apps/spectracraft-gpui/src/{app.rs,transport.rs,bridge.rs}`, `spectracraft-mono/src/platform.rs`.
5. **Development priority**: `P1` (Dedicated Windows GPUI lifecycle campaign after Checkpoint 9 acoustic foundation stabilizes).
6. **Implementation prerequisites**: Windows `x86_64-pc-windows-msvc` host or dedicated CI diagnostic run isolating `transport.toggle()/stop()` vs `SpectraCraftGpuiApp` drop with backtrace/minidump enabled.
7. **Expected engineering benefit**: Brings `Sole Native GPUI Desktop (Windows (x86_64))` to `PASS` (`9/10` CI green alongside Linux/macOS) and hardens Windows WASAPI/COM audio device teardown in production.
8. **Potential regression risks**: Touching `TransportController` or `platform.rs` carelessly could mask real desktop playback errors on Linux/macOS/Windows; must keep production playback real and never mock audio hardware in shipping code.
9. **Measurable completion criteria**: `cargo test --locked -p spectracraft-gpui -- --test-threads=1`, `cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings`, and `cargo fmt -p spectracraft-gpui -- --check` all exit `0` on `windows-latest` in `.github/workflows/desktop-ci.yml`.
10. **Relevant Bible requirement identifiers**: `SC-PLATFORM-01`, `SC-PLATFORM-02`, `SC-MEDIA-03`, `SC-VERIFY-01`.
11. **Dependencies on other development objectives**: Independent of `spectracraft-mono` Stage 1 DSP (`RD-ACOUSTIC-001`).

#### `RD-POLY-001` — Polyphonic Multi-String Guitar Chord & Sympathetic-String Decomposition (`GuitarSet` Room-Mic `04_Jazz1` & `00_BN1`)
1. **Persistent tracking identifier**: `RD-POLY-001`
2. **Supporting evidence or research rationale**: Canonical `manifest.json` `V14` fails on the two JAMS-annotated `GuitarSet` room-mic recordings (`real_guitarset_04_jazz1_200_b_solo_mic` dev: `prec=0.8000, rec=0.9231, off_prec=0.7467, off_rec=0.8615, facc=0.8730, K=4 multi-pitch A0 0.7536/0.8000`; untouched validation `real_guitarset_00_bn1_129_eb_solo_mic`: `prec=0.6761, rec=0.6761, facc=0.5751, K=4 A0 0.5873/0.5211`), because `GuitarPitched` currently sets `max_poly_voices = 1` (`reperform.rs:5911–5919`) and tracks a single dominant string per frame while jazz/bossa-nova comping sustains 2–4 simultaneous plucked strings plus sympathetic open-string ringing.
3. **Current implementation status & `SC-GOV-05` class**: `Pending` · `Known limitation` & `Development recommendation`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`GuitarPitched` multi-string iterative harmonic subtraction + per-string plucked modal decay tracking), `spectracraft-mono/src/string_state.rs`.
5. **Development priority**: `P1` (Primary remaining `V14` blocker after clean-source `SC-ACOUSTIC-01` foundation).
6. **Implementation prerequisites**: Completion of `RD-ACOUSTIC-001`, `RD-EVAL-001`, and `RD-BOUND-001` so multi-voice harmonic ownership and plucked decay calibration are proven on clean studio references first (`clean_guitarset_hex_*`, `clean_pianotriad_*`).
7. **Expected engineering benefit**: Enables genuine `K<=4` multi-string acoustic/electric guitar chord reconstruction on single-instrument polyphonic takes without bleeding original PCM.
8. **Potential regression risks**: High risk of overtone-as-second-string false positives (`PRB-10`, `PRB-11`) or degrading `real_monniaux_slow_solo_20110108` and single-line `holdout_guitarset_p01_*` envelope correlation (`0.9655` / `0.9698`) if plucked overtone decay rates mismatch.
9. **Measurable completion criteria**: `04_Jazz1` (tuned on `development` only) and untouched `00_BN1` (`validation`) satisfy frozen `criteria.json` (`>= 0.95` precision/recall/frame accuracy, `<= 0.01` false voicing) in `A0` with zero regression on `PRB-10` and `holdout_guitarset_p01_*`.
10. **Relevant Bible requirement identifiers**: `SC-ACOUSTIC-01`, `SC-REGRESS-01`, `SC-DSP-01`, `SC-LIB-014`.
11. **Dependencies on other development objectives**: Depends on `RD-ACOUSTIC-001` and `RD-DSP-001`.

#### `RD-ACOUSTIC-002` — Bowed & Sustained Onset/Offset Taper Segmentation Under `±50 ms` Event Tolerances
1. **Persistent tracking identifier**: `RD-ACOUSTIC-002`
2. **Supporting evidence or research rationale**: Even after accounting for `v1.0.0` `-16.48 dB` annotation truncation (`RD-BOUND-001`), slow bowed attacks (`clean_tinysol_violin_g3/a4/e5/e6_mf`, `clean_tinysol_contrabass_e2_mf`) exhibit `30–90 ms` onset-ramp differences between smooth bow-hair engagement and discrete `silence_floor` note-start thresholding.
3. **Current implementation status & `SC-GOV-05` class**: `Verified` for clean bowed strings (`11/11` `TinySOL` bowed fixtures `onset_abs_error_s = 0.000–0.045 s <= 50 ms`, `0` post-release re-attacks, `0.00%` silent false voicing in `CSB-STR-01..03`) / `Pending` for remaining clean winds/brass (`Step S5`) · `Protected improvement` (bowed strings) & `Development recommendation` (winds/brass).
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (settled-pitch initial bow-pressure stabilization, `< 35 ms` orphan sub-octave bow-catch pruning, and `>= 3.0`-period `H1..H18` causal harmonic-comb onset-foot backtrack).
5. **Development priority**: `P1` (Bowed-string scope complete; re-verify on clean woodwinds/brass in `Step S5`).
6. **Implementation prerequisites**: `RD-BOUND-001` Stage 6 ground-truth onset/offset separation so engine onset lag is measured against physical bow-engagement onset rather than truncated `-16.5 dB` thresholds.
7. **Expected engineering benefit**: Preserves gradual `pp -> mf` bow/breath attack transients and aligns `Note.start` with actual acoustic emergence within `±50 ms`.
8. **Potential regression risks**: Pre-onset breath/room-noise false triggers (`PRB-11` ghost-note rejection, `false_voicing_unvoiced_rate <= 0.01`).
9. **Measurable completion criteria**: Met on `11/11` clean bowed strings (`onset_abs_error_s <= 45 ms`, `0.00%` silent false voicing); extend to clean woodwinds/brass during `Step S5` while keeping `ctrl_true_silence` at `0` events.
10. **Relevant Bible requirement identifiers**: `SC-ACOUSTIC-01`, `SC-REGRESS-01`, `SC-DSP-03`.
11. **Dependencies on other development objectives**: Depends on `RD-BOUND-001`.

#### `RD-F0-001` — Ultra-Quiet Calibrated `pp` Low-Brass / Low-Reed Periodicity Near Room Noise Floor (`< -50 dBFS`)
1. **Persistent tracking identifier**: `RD-F0-001`
2. **Supporting evidence or research rationale**: `clean_tinysol_tuba_fs1_pp` (`46.25 Hz`, peak `-33.4 dBFS`, sustain `-50 dBFS`) achieves `100%` within-50c accuracy on voiced frames (`91.18%` `v2` coverage), leaving `8.82%` missed voicing at the quietest `pp` breath onset/release edges where 1st-percentile `silence_floor` (`0.00035`) approaches ambient studio floor.
3. **Current implementation status & `SC-GOV-05` class**: `Verified` for `clean_tinysol_tuba_fs1_pp` (`CSB-BRS-01`: `50c = 1.0`, `mae = 4.088 c`, `oct = 0`, `onset = 5 ms`, `sil = 0.0`, `stage9_11_quiet_pp_low_brass_46hz_sustain_no_subcycle_rms_fragmentation` passing) · `Protected improvement`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`coherent_quiet_period` multi-period phase-coherence tracking).
5. **Development priority**: `P2`.
6. **Implementation prerequisites**: `RD-BOUND-001` dynamic-floor analysis.
7. **Expected engineering benefit**: Extends clean low-frequency (`28–65 Hz`) `pp` voicing continuity down to `+6 dB` SNR without raising false voicing on room rumble.
8. **Potential regression risks**: Low-frequency HVAC/stand rumble false notes (`PRB-11`).
9. **Measurable completion criteria**: `clean_tinysol_tuba_fs1_pp` `v2`/`v3` voicing coverage `>= 0.95` with `0.0%` silent false voicing and `0` events on `ctrl_true_silence`.
10. **Relevant Bible requirement identifiers**: `SC-ACOUSTIC-01`, `SC-DSP-04`, `SC-REGRESS-01`.
11. **Dependencies on other development objectives**: `RD-BOUND-001`.

#### `RD-F0-002` — Rejected Approach: Unconditional YIN Sub-Octave Override Without Clean-Fundamental Guard
1. **Persistent tracking identifier**: `RD-F0-002`
2. **Supporting evidence or research rationale**: During Checkpoint 9 (`59acdba6`), penalizing `f0` whenever `sub_odd_count >= 2` or `sub_h1_amp >= 0.022 * max_spec` without checking `cur_is_clean_fundamental` (`d_cur <= 0.14`) allowed aperiodic flute jet/breath turbulence near `0.5 * f0` to pull `real_medley_solos_flute_track161` down an octave on `15.0%` of frames (`v1` within-50c `75.00%`). Guarding sub-octave demotion with positive YIN fundamental proof (`reperform.rs:5813–5820`) eliminated those octave-down flips (`15.0% -> 0.0%`, coverage `83.02% -> 95.28%`).
3. **Current implementation status & `SC-GOV-05` class**: `Verified` (guard active) · `Rejected approach` (unconditional sub-octave override permanently rejected).
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`cur_is_clean_fundamental`), `spectracraft-mono/tests/acoustic_fundamental_regressions.rs`.
5. **Development priority**: `Permanent Guardrail` (Completed / Do Not Repeat).
6. **Implementation prerequisites**: None (enforced in `PRB-05`).
7. **Expected engineering benefit**: Prevents future contributors from re-introducing sub-octave breath/bow noise flips when tuning low-register missing-fundamental recovery.
8. **Potential regression risks**: Removing `cur_is_clean_fundamental` immediately breaks `PRB-05` (`flute_track161` & `clean_fundamental_resists_aperiodic_suboctave_breath_turbulence`).
9. **Measurable completion criteria**: Maintained permanently via `PRB-05` regression check.
10. **Relevant Bible requirement identifiers**: `SC-GOV-05`, `SC-REGRESS-01`, `SC-ACOUSTIC-01`.
11. **Dependencies on other development objectives**: None.

#### `RD-DSP-001` — Legacy `GuitarPitched` (`analyze_guitar`) Envelope Calibration Unification (`clean_guitarset_hex_a3_single`)
1. **Persistent tracking identifier**: `RD-DSP-001`
2. **Supporting evidence or research rationale**: `clean_guitarset_hex_g3_single` achieved `envelope_correlation = 0.9781`, whereas `clean_guitarset_hex_a3_single` (`110 Hz`, routed via `GuitarPitched`) achieved `1.0000` F0 accuracy (`0.0%` octave error) but `envelope_correlation = 0.4421` (`FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.md` §3.3) because `calibrate_level_steps` uses fixed guitar string damping constants that decay faster than lightly damped acoustic hexaphonic open `A2/A3` strings.
3. **Current implementation status & `SC-GOV-05` class**: `Verified` (`CSB-STR-04`: `clean_guitarset_hex_a3_single` `env_r = 0.9983`, `hex_g3` `env_r = 0.99667`, `ctrl_clean_plucked_guitar_single_and_fifth_overlap_v1` `env_r = 0.99973`; `stage9_11_plucked_acoustic_guitar_decay_envelope_and_two_string_fifth_dyad` passing) · `Protected improvement`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`calibrate_level_steps` vs `calibrate_source_struck_level_steps` sustain-relief alignment).
5. **Development priority**: `P2`.
6. **Implementation prerequisites**: Protect `ctrl_guitar_plucked_arpeggio`, `ctrl_guitar_semitone_legato`, `real_monniaux_slow_solo_20110108`, and `holdout_guitarset_p01_*` (`PRB-10`).
7. **Expected engineering benefit**: Raises lightly damped acoustic-guitar decay `envelope_correlation` from `~0.44` to `>= 0.90` without late-tail swells.
8. **Potential regression risks**: Altering `calibrate_level_steps` can change `Monniaux` or `GuitarSet` re-pick transient crest factors (`PRB-10`).
9. **Measurable completion criteria**: `clean_guitarset_hex_a3_single` `envelope_correlation >= 0.88` with `0` regressions on `PRB-07` and `PRB-10`.
10. **Relevant Bible requirement identifiers**: `SC-ACOUSTIC-01`, `SC-REGRESS-01`, `SC-DSP-03`.
11. **Dependencies on other development objectives**: Feeds into `RD-POLY-001`.

#### `RD-DSP-002` — Rejected Approach: Uncalibrated Modal Decay Sharing Guitar `calibrate_level_steps` on Piano/Mallets
1. **Persistent tracking identifier**: `RD-DSP-002`
2. **Supporting evidence or research rationale**: In `59acdba6`, `KeyboardStruck` (`clean_qm_piano_c4/c5_isolated`) used guitar `calibrate_level_steps` during analysis while rendering through slower `build_source_note_modes` modal carriers, causing double decay compensation and a `+17.7 dB` late-tail swell plus a false second note (`pitched_precision = 0.50` on `piano_c5`). Replaced in `rev 16` by `calibrate_source_struck_level_steps` monotonic bisection (`piano_c5` precision `0.50 -> 1.00`, `env_corr = 0.9975`).
3. **Current implementation status & `SC-GOV-05` class**: `Verified` (fix active) · `Rejected approach` (cross-carrier level calibration permanently rejected).
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`calibrate_source_struck_level_steps`).
5. **Development priority**: `Permanent Guardrail` (`PRB-07`).
6. **Implementation prerequisites**: None.
7. **Expected engineering benefit**: Guarantees analysis level calibration always models the exact synthesis modal carrier (`eff_unit_at`).
8. **Potential regression risks**: Guarded by `struck_modal_level_calibration_eliminates_late_tail_swell_while_preserving_crescendo`.
9. **Measurable completion criteria**: `PRB-02` and `PRB-07` remain green.
10. **Relevant Bible requirement identifiers**: `SC-GOV-05`, `SC-REGRESS-01`.
11. **Dependencies on other development objectives**: None.

#### `RD-POLY-002` — Polyphonic Overtones vs Legitimate Octave Doublings (`1:2` Interval Disambiguation)
1. **Persistent tracking identifier**: `RD-POLY-002`
2. **Supporting evidence or research rationale**: `reperform.rs:6716–6728` strictly rejects `2 * fc` (`k = 2..16`) as a secondary voice to prevent single-note harmonics (e.g., `piano_c4` stiff overtones or `bassoon_e4` strong `H2`) from spawning false octave-up voices (`PRB-01`, `PRB-02`, `PRB-12`). Consequently, true `1:2` octave double-stops on a single instrument cannot yet emit a second simultaneous `2 * f0` voice without independent spectral-envelope excess-energy proof.
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Known limitation` & `Research hypothesis`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (secondary-voice harmonic subtraction), `scripts/verify-rendered-frequencies.py`.
5. **Development priority**: `P2`.
6. **Implementation prerequisites**: Validated source-specific harmonic spectral-slope priors (`P4` family models) so excess `H2, H4, H6` energy can be distinguished from bright single notes (`oboe`, `bassoon`, `violin` sul ponticello).
7. **Expected engineering benefit**: Supports true `1:2` octave intervals on piano/guitar/strings without false octave voices on bright monophonic timbres.
8. **Potential regression risks**: High risk of false octave-up extra voices on `bassoon`, `oboe`, `trumpet`, and `violin` (`PRB-01`, `PRB-08`).
9. **Measurable completion criteria**: `>= 0.85` simultaneous coverage on clean octave-interval fixtures while maintaining `0.0%` false extra voice rate across all `36` monophonic clean-reference recordings.
10. **Relevant Bible requirement identifiers**: `SC-ACOUSTIC-01`, `SC-REGRESS-01`.
11. **Dependencies on other development objectives**: `RD-PHYS-001` (`P4` family models).

#### `RD-EVAL-002` — Versioned Upgrade of Primary Rust Qualification Scorer (`source_qualification.rs` `v2.2.0` Proposal)
1. **Persistent tracking identifier**: `RD-EVAL-002`
2. **Supporting evidence or research rationale**: `spectracraft-mono/src/source_qualification.rs` (`v2.1.0`) currently uses a fixed `-46.02 dBFS` (`5e-3`) RMS gate in `mono_yin_v1_1` (muting calibrated `pp` sources like `tuba_fs1_pp`) and unguarded monophonic YIN on original recordings inside `contour` (misclassifying formant-dominated `bassoon_e4` `H2` on the original recording). Kept untouched during Checkpoint 9 to preserve frozen scorer comparability.
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Development recommendation`.
4. **Affected components**: `spectracraft-mono/src/source_qualification.rs`, `spectracraft-mono/source-qualification/PROTOCOL.md`.
5. **Development priority**: `P2` (Execute only in an explicitly authorized scorer-version bump pass with side-by-side `v2.1.0` vs `v2.2.0` reporting).
6. **Implementation prerequisites**: Validation of `v3` independent Python evaluator (`RD-EVAL-001`) and Stage 6 noise-floor-relative gating (`RD-BOUND-001`).
7. **Expected engineering benefit**: Aligns `spectracraft-qa` native qualification metrics with noise-floor-relative SNR gating and formant-safe reference tracking while retaining `v2.1.0` historical numbers.
8. **Potential regression risks**: Changing `source_qualification.rs` without dual-version output could obscure engine vs scorer attribution (`SC-DSP-05`).
9. **Measurable completion criteria**: `spectracraft-qa` emits both `scorer_v2_1` (frozen) and `scorer_v2_2` (SNR-relative + formant-verified) metrics side-by-side with `100%` backward parity on `scorer_v2_1`.
10. **Relevant Bible requirement identifiers**: `SC-DSP-05`, `SC-ACOUSTIC-01`, `SC-VERIFY-02`.
11. **Dependencies on other development objectives**: `RD-EVAL-001`, `RD-BOUND-001`.

#### `RD-BOUND-002` — Three-Phase Acoustic Event Annotation Schema (`Onset -> Active Release -> Passive Resonance End`)
1. **Persistent tracking identifier**: `RD-BOUND-002`
2. **Supporting evidence or research rationale**: Musical note-off (`active_release_s`, e.g., damper release, bow lift, breath stop) and physical acoustic silence (`passive_resonance_end_s`, where body/string/reed ringing drops below room noise `+6 dB`) are distinct physical events (`CLEAN_REFERENCE_BOUNDARY_AND_PARTITION_AUDIT.md`). Single `[onset_s, offset_s]` intervals conflate the two.
3. **Current implementation status & `SC-GOV-05` class**: `In Progress` (v1.1 sidecar schema in Stage 6) · `Development recommendation`.
4. **Affected components**: `spectracraft-mono/source-qualification/clean-reference-manifest-v1.1.json`, `spectracraft-mono/src/source_qualification.rs`.
5. **Development priority**: `P2`.
6. **Implementation prerequisites**: Stage 6 (`RD-BOUND-001`) empirical measurements across all `37` clean-reference recordings.
7. **Expected engineering benefit**: Evaluates active excitation precision (`[onset_s, active_release_s]`), natural decay preservation (`[active_release_s, passive_resonance_end_s]`), and post-resonance silence (`> passive_resonance_end_s`) without penalizing physical ringing.
8. **Potential regression risks**: Must never excuse genuine post-note stuck-oscillator bugs (`false_post_offset_excitation_rate` must still require monotonic exponential energy decay).
9. **Measurable completion criteria**: Versioned `v1.1` annotations distinguish active sustain from monotonically decaying passive resonance and reject non-decaying post-release energy.
10. **Relevant Bible requirement identifiers**: `SC-DSP-03`, `SC-DSP-05`, `SC-ACOUSTIC-01`.
11. **Dependencies on other development objectives**: `RD-BOUND-001`, `RD-EVAL-002`.

---

### P2 & P3 — Deferred Modeling, Architecture, Performance, Resource, Security, Dependency, UI, Capture & Packaging Items (`Section 17`)

#### `RD-PHYS-001` — Phase `P4` Dedicated Physical Excitation & Formant Models (Bowed Friction, Reed/Lip-Reed, Inharmonic Piano)
1. **Persistent tracking identifier**: `RD-PHYS-001`
2. **Supporting evidence or research rationale**: `IMPLEMENTATION_PLAN.md` Phase `P4` reserves dedicated continuous bow-hair slip/stick noise, woodwind jet/reed formant envelopes, brass nonlinear lip-reed brightness scaling with dynamic level, and per-register piano longitudinal/transverse partial coupling until `P3` and `SC-ACOUSTIC-01` clean-source qualification pass.
3. **Current implementation status & `SC-GOV-05` class**: `Not Started` · `Deferred development`.
4. **Affected components**: `spectracraft-mono/src/{reperform.rs,acoustics_physics.rs,string_state.rs,reference_profiles.rs}`.
5. **Development priority**: `P2` (Deferred per Directive Section 17 & `IMPLEMENTATION_PLAN.md`).
6. **Implementation prerequisites**: `SC-ACOUSTIC-01` clean-source foundation (`RD-ACOUSTIC-001`, `RD-ACOUSTIC-002`, `RD-POLY-001`) and `P3` solo-voice real-recording + `V18` listening gate.
7. **Expected engineering benefit**: Improves timbral realism and dynamic harmonic-tilt fidelity across bowed strings, winds, brass, and concert grand piano while remaining 100% source-free.
8. **Potential regression risks**: Altering modal weights/formants can shift `envelope_correlation` or centroid balance on `PRB-01..PRB-10`.
9. **Measurable completion criteria**: Each family increment passes dedicated synthetic controls, held-out real-recording `A0` gates, and blind raw + gain-matched human listening (`V18`).
10. **Relevant Bible requirement identifiers**: `SC-LIB-014`, `SC-ACOUSTIC-01`, `SC-DSP-01`, `SC-REGRESS-01`.
11. **Dependencies on other development objectives**: `RD-ACOUSTIC-001`, `RD-POLY-001`, `RD-VERIFY-001`.

#### `RD-PHYS-002` — Time-Varying Spectral-Envelope Capture in `ReferenceShape` for Non-Voice Acoustic Instruments
1. **Persistent tracking identifier**: `RD-PHYS-002`
2. **Supporting evidence or research rationale**: `SoloVoice` (`voice_model.rs`) already captures a source-free 24-band Bark/ERB time-varying spectral envelope + 4-band aperiodicity, whereas non-voice pitched paths summarize per-note modal weights (`Shape`) plus scalar `level_steps`, losing intra-note brightness swells (e.g., brass `pp -> ff` cuivre bloom or bowed sul tasto -> sul ponticello).
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Research hypothesis` & `Development recommendation`.
4. **Affected components**: `spectracraft-mono/src/{reperform.rs,shape_profile.rs}`.
5. **Development priority**: `P3` (Deferred).
6. **Implementation prerequisites**: `SC-ACOUSTIC-01` completion; strict `validate_source_free_packet()` verification ensuring low-dimensional Bark/cepstral tilt coefficients cannot encode source waveform/phase (`SC-DSP-01`).
7. **Expected engineering benefit**: Captures expressive intra-note timbral evolution without copying source residuals or PCM.
8. **Potential regression risks**: Schema migration on `cues.json` (`V10` backward compatibility required) and strict source-leakage audit (`V04`).
9. **Measurable completion criteria**: Backward-compatible `serde(default)` `Performance` schema passes `V04` fresh-process isolation and improves brass/bowed spectral-centroid correlation on `pp -> ff` swells.
10. **Relevant Bible requirement identifiers**: `SC-DSP-01`, `SC-LIB-004`, `SC-LIB-010`, `SC-PROJECT-02`.
11. **Dependencies on other development objectives**: `RD-PHYS-001`.

#### `RD-ARCH-001` — Modular Decomposition of `spectracraft-mono/src/reperform.rs` (`10,459` Lines)
1. **Persistent tracking identifier**: `RD-ARCH-001`
2. **Supporting evidence or research rationale**: `spectracraft-mono/src/reperform.rs` has grown to `10,459` lines (`423 KiB`), combining F0/multi-pitch analysis, per-family configs, modal/sustained level calibration, `DryRenderInstructions`, `A0/A1` pitch interpretation, and dry synthesis in one file, increasing compile footprint and cognitive load.
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Architectural risk` & `Development recommendation`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` -> cohesive private submodules (`reperform/{f0_tracker,poly_voices,level_calibration,pitch_interpretation,dry_synth}.rs`) re-exported identically from `reperform`.
5. **Development priority**: `P2` (Execute only in a pure behavior-preserving structural pass, never mixed with DSP edits per `SC-REGRESS-01`).
6. **Implementation prerequisites**: Stable `record_revision: 17` acoustic checkpoint so bit-identical SHA-256 output across all `22 + 37 + 6` WAVs proves zero behavioral drift.
7. **Expected engineering benefit**: Faster incremental review, cleaner unit-test boundaries, and lower merge/edit blast radius while preserving 100% public Rust API compatibility.
8. **Potential regression risks**: Visibility or floating-point evaluation-order drift if refactored alongside logic changes; must be a pure move-only commit verified by bit-identical `qualification-evidence-pack-files.sha256` and `SOURCE-SHA256.json` update.
9. **Measurable completion criteria**: Zero public API changes, `100%` bit-identical `dry_candidate.wav` and `cues.json` SHA-256 digests across the entire corpus, and passing `SOURCE-SHA256.json` + 3-crate Clippy/tests.
10. **Relevant Bible requirement identifiers**: `SC-CRAFT-02`, `SC-VERIFY-03`, `SC-REGRESS-01`.
11. **Dependencies on other development objectives**: Execute after `RD-ACOUSTIC-001` stabilizes.

#### `RD-PERF-001` — Pre-Allocated Scratch Buffers in Frame-Wise FFT/YIN Analysis & Modal Calibration Loops
1. **Persistent tracking identifier**: `RD-PERF-001`
2. **Supporting evidence or research rationale**: `analyze_pitched_with_config` and `calibrate_source_struck_level_steps` allocate per-frame `Vec` buffers (`prom_peaks`, side-median sort slices in `local_harm_amp_prom`) across multi-second files (`984,506`-sample `00_BN1`, `216s` `pamies_vila_cello`).
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Development recommendation`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs`.
5. **Development priority**: `P3`.
6. **Implementation prerequisites**: Measured allocation/flamegraph profile (`SC-PERF-01`) on `pamies_vila_cello` and `00_BN1` after acoustic qualification stabilizes.
7. **Expected engineering benefit**: Reduces heap churn and Stage 1 analysis wall-clock latency by `20–35%` on multi-minute solo takes with bit-identical numerical output.
8. **Potential regression risks**: Scratch-buffer state carry-over across frames if not cleared deterministically (`V15`).
9. **Measurable completion criteria**: Bit-identical `cues.json` and `dry_candidate.wav` SHA-256s (`V15`) with measured wall-clock reduction recorded on declared hardware (`SC-PERF-01`).
10. **Relevant Bible requirement identifiers**: `SC-PERF-01`, `SC-DSP-06`.
11. **Dependencies on other development objectives**: `RD-ARCH-001`.

#### `RD-PHYS-003` / `RD-PROFILE-001` — Deferred Deterministic Clean-Profile Reference Comparison Layer (Non-Destructive, Performance-Preserving)
1. **Persistent tracking identifier**: `RD-PROFILE-001`
2. **Supporting evidence or research rationale**: Recorded `2026-12-19` under `SC-VALIDATE-01` (`SPECTRACRAFT_BIBLE.md` §22): the long-term purpose of verified clean-instrument baselines (starting with clean strings `CSB-STR-01`) is deterministic comparison of incoming single-source recordings against empirically measured clean references. Comparing an incoming recording against a verified clean profile can distinguish three outcomes: (1) matches the tested clean profile within declared tolerances, (2) contains measurable acoustic content outside that profile, or (3) falls beyond available measured evidence. A mismatch alone cannot establish which sound component should be removed, and regeneration must preserve the incoming performance's notes, timing, and expression while using verified clean behavior strictly as a physical synthesis reference.
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Deferred development` (design boundary locked; zero profile-matching code permitted until clean baselines are measured and frozen).
4. **Affected components**: `spectracraft-mono/src/{reference_profiles.rs,shape_profile.rs,reperform.rs}` (future read-only comparison & uncertainty reporting).
5. **Development priority**: `P3` (Deferred behind clean-family baseline graduation in Section 0).
6. **Implementation prerequisites**: Verified, frozen clean-strings baselines (`CSB-STR-01` and Steps `S2–S4`) in `PROTECTED_REGRESSION_REGISTRY.md`.
7. **Expected engineering benefit**: Provides honest, evidence-bounded profile-fit vs out-of-profile vs beyond-evidence diagnostics without destroying musical expression or blending source PCM.
8. **Potential regression risks**: Treating profile divergence as an automatic noise-removal mask would violate Invariants `#2`, `#3`, and `#8`; strictly prohibited by `SC-VALIDATE-01`.
9. **Measurable completion criteria**: Deterministic comparison reports distinguish match / out-of-profile / beyond-evidence states accurately on known fixtures while preserving `100%` of the performer's notes, micro-timing, and pitch contour.
10. **Relevant Bible requirement identifiers**: `SC-VALIDATE-01`, `SC-DSP-01`, `SC-LIB-004`, `SC-GOV-01..05`.
11. **Dependencies on other development objectives**: `RD-STRINGS-001` and clean-strings graduation (`Steps S1–S4`).

#### `RD-RES-001` — Out-of-Tree `CARGO_TARGET_DIR`, Single-Family Corpus Acquisition & Bounded Container Execution
1. **Persistent tracking identifier**: `RD-RES-001`
2. **Supporting evidence or research rationale**: Compiling release artifacts inside `/app/applet/target` wedged workspace filesystem synchronization (`Timed out waiting for applet file system condition to be met`, permanently recorded as a **`Rejected approach`** in `SPECTRACRAFT_BIBLE.md` §22). Furthermore, in `4.0 GiB` cgroup containers where `/tmp` is RAM-backed (`shared` memory), compiling a second Cargo feature graph (`--no-default-features --features plugin-ffi`) on top of an uncleaned incremental `target/debug` (`814 MiB`) + `/tmp/cargo` (`988 MiB`) + `/tmp/rustup` (`600 MiB`) exceeds `4.0 GiB` during `rustc -j2` and triggers a mid-turn container OOM respawn (`Verified discovery`, `2026-12-20`). Setting `CARGO_TARGET_DIR=/tmp/spectracraft-target` outside `/app/applet`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`, `CARGO_BUILD_JOBS=1`, pruning `/tmp/cargo/registry/cache`, and cleaning `/tmp/spectracraft-target` before switching Cargo feature sets keeps `/tmp` under `1.6 GiB` and maintains **`2.0–2.2 GiB` free RAM** across every gate.
3. **Current implementation status & `SC-GOV-05` class**: `Verified` (governance & workflow proven across full Rust/Clippy/plugin-ffi/13-fixture clean-strings verification) · `Mandatory requirement` (`SC-RESOURCE-01`, `SC-VALIDATE-01`), `Verified discovery` (`4.0 GiB` RAM-backed `/tmp` OOM prevention), & `Rejected approach` (`/app/applet/target` builds and multi-family simultaneous sweeps).
4. **Affected components**: `SPECTRACRAFT_BIBLE.md` (`SC-RESOURCE-01`, `SC-VALIDATE-01`), `GEMINI.md` (Rules 9–10), `spectracraft-mono/source-qualification/PROTOCOL.md`.
5. **Development priority**: `P0` (Standing operational rule on every pass).
6. **Implementation prerequisites**: Verify `free -h`, `df -h /tmp`, `0` stray processes, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, and `SOURCE-SHA256.json` parity before compiling in `/tmp/spectracraft-target`, and clear `/tmp/spectracraft-target` before switching Cargo feature graphs.
7. **Expected engineering benefit**: Eliminates synchronized-filesystem hangs, `4.0 GiB` RAM-backed `/tmp` container OOM respawns, and unrecoverable partial multi-family campaigns.
8. **Potential regression risks**: Ephemeral `/tmp` loss across container recycles; mitigated by persisting concise measurement JSON/MD reports and compact source-only checkpoints immediately after each single-family pass.
9. **Measurable completion criteria**: Zero `/app/applet/target` directory creation, `>= 1.8 GiB` available RAM maintained across sequential Cargo feature gates, zero filesystem sync stalls, and complete single-family pass execution within bounded turn budgets.
10. **Relevant Bible requirement identifiers**: `SC-RESOURCE-01`, `SC-VALIDATE-01`, `SC-CONTINUITY-01`, `SC-EVIDENCE-01`.
11. **Dependencies on other development objectives**: Supports all roadmap items.

#### `RD-SEC-001` — Standing File-Import, Archive-Stream, FFI & Path-Confinement Security Posture
1. **Persistent tracking identifier**: `RD-SEC-001`
2. **Supporting evidence or research rationale**: Standing Security & Robustness audits (`AUDIT_PROGRESS.md` `rev 14–16`) verify `0` secrets, 100% native Rust boundary, RIFF/JSON/SHA-256 validation before session mutation, fresh child-process `V04` source isolation, owner-only `0700/0600` temp dirs, `catch_unwind` across C-ABI FFI (`plugin_host.rs`), `512 MiB` `RevisionLedger` quota, and `256 MiB` cumulative `bench.rs` ZIP streaming cap. Any future `clean-reference-manifest-v1.1.json` or reacquisition script addition must maintain strict SHA-256/CRC-32 verification and path-traversal rejection.
3. **Current implementation status & `SC-GOV-05` class**: `Implemented` (ongoing gate) · `Mandatory requirement`.
4. **Affected components**: `spectracraft-mono/src/{app_session.rs,session_ledger.rs,plugin_host.rs,bench.rs,source_qualification.rs}`, `src-tauri/src/lib.rs`, `scripts/reacquire-*.py`.
5. **Development priority**: `P0` (Standing gate on every file/manifest/IPC/export change).
6. **Implementation prerequisites**: Run `.agents/skills/security-robustness-check/SKILL.md` / `SPECTRACRAFT_BIBLE.md` §09 checklist before handoff.
7. **Expected engineering benefit**: Prevents path traversal, source-file overwrite, PCM smuggling, unbounded memory allocation, and unverified external corpus ingestion.
8. **Potential regression risks**: Bypassing hash checks in test/evaluation scripts could admit corrupted or mismatched audio.
9. **Measurable completion criteria**: Critical `1–5`, High `6–9 & 11`, and Medium `12–15` checklist items `PASS` on every revision.
10. **Relevant Bible requirement identifiers**: `SC-SEC-01`, `SC-SEC-02`, `SC-API-01`, `SC-API-02`, `SC-STORE-01..03`, `SC-EXPORT-01..02`.
11. **Dependencies on other development objectives**: Applies to all stages.

#### `RD-DEP-001` — Upstream Transitive `unmaintained` Advisories (`chrono`, `ttf-parser`, `zvariant`, `zbus_names`, `zvariant_derive`)
1. **Persistent tracking identifier**: `RD-DEP-001`
2. **Supporting evidence or research rationale**: GitHub Actions Run `47546810096` (`Job 145757154363`) and `CRAFT_LIBS_MAINTENANCE.md` §5 confirm `0` security vulnerabilities (`0` `error[vulnerability]`), `0` wildcards, and `0` yanked crates, while `unmaintained = "all"` in `deny.toml` / `spectracraft-mono/deny.toml` flags `5` root / `4` core / `1` Tauri upstream transitive `unmaintained` advisories: `RUSTSEC-2026-0543` (`chrono 0.4.45` via `craft-libs` & `zed`), `RUSTSEC-2026-0192` (`ttf-parser 0.25.1` via `zed`), and `RUSTSEC-2026-0370/0371/0372` (`zvariant 5.15.1`, `zbus_names 4.3.5`, `zvariant_derive 5.15.1` via `rfd 0.15.4 -> ashpd 0.11.1` and `zed` `gpui_linux -> oo7 0.6.0 -> ashpd 0.13.13`). Upstream `craft-libs` and `zed` `HEAD` still depend on `chrono 0.4`, `ttf-parser 0.25`, and `ashpd 0.13`.
3. **Current implementation status & `SC-GOV-05` class**: `Blocked` (upstream) · `Known limitation` & `Deferred development` (frozen pins preserved per Directive Sections 6 & 17).
4. **Affected components**: `Cargo.toml`, `Cargo.lock`, `src-tauri/Cargo.lock`, `deny.toml`, `spectracraft-mono/deny.toml`, `CRAFT_LIBS_MAINTENANCE.md`.
5. **Development priority**: `P2` (Deferred to a dedicated authorized dependency pass once upstream `craft-libs` & `zed` migrate and interactive Linux portal file-dialog testing is available for `rfd = "=0.18.0"`).
6. **Implementation prerequisites**: Upstream `storytold/craft-libs` migration off `chrono`, upstream `zed` GPUI migration off `chrono`/`ttf-parser`/`oo7 0.6`, and interactive Wayland/X11 host verification of `rfd 0.18.0` (`zbus 6`).
7. **Expected engineering benefit**: Clears `Job 145757154363` (`cargo-deny` unmaintained check) without suppressing advisories (`unmaintained = "all"` remains honest).
8. **Potential regression risks**: Prematurely bumping `zed` or `craft-libs` during acoustic work risks GPUI ABI/shader breakage and lockfile churn (`SC-CRAFT-01`, `SC-WORKSPACE-02`).
9. **Measurable completion criteria**: `cargo deny --locked check advisories bans licenses sources` exits `0` across all 3 graphs under `unmaintained = "all"` with full Section 3 `CRAFT_LIBS_MAINTENANCE.md` verification passing.
10. **Relevant Bible requirement identifiers**: `SC-CRAFT-01`, `SC-WORKSPACE-02`, `SC-VERIFY-03`, `SC-UPDATE-01`.
11. **Dependencies on other development objectives**: Independent of Stage 1 DSP; requires interactive desktop host (`RD-VERIFY-001`).

#### `RD-UI-001` — Deferred GPUI Spatial 2D/3D Room Wireframe, Time×Frequency Marquee & Multi-Layer Dock
1. **Persistent tracking identifier**: `RD-UI-001`
2. **Supporting evidence or research rationale**: `SPECTRACRAFT_BIBLE.md` §21 Stage 3 inventory and `docs/checkpoints/checkpoint8/UI_CAPABILITY_AUDIT.md` document that core GPUI workflows (`Open/Save/Reopen/Close`, 138-source cascading menus, 6-stage pitch lineage, transactional `Preview/Apply/Cancel`, per-note/chord patches, Stage 2 time-range edits, numeric Stage 3–5 controls, PDF/DOCX/MD & DAW exports) are active, while interactive 2D/3D room wireframe plans, graphical Stage 2 `min_hz..max_hz` marquee drag, and multi-layer harmonic/noise remix dock remain deferred UI enhancements over existing `spectracraft-mono` core APIs.
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Deferred development` (explicitly deferred per Directive Section 17).
4. **Affected components**: `apps/spectracraft-gpui/src/{app.rs,audio_canvas.rs,inspector.rs}`.
5. **Development priority**: `P3` (Deferred until `SC-ACOUSTIC-01` passes).
6. **Implementation prerequisites**: `SC-ACOUSTIC-01` completion and `RD-PLAT-001` Windows GPUI CI green.
7. **Expected engineering benefit**: Exposes existing Rust frequency-masked `RegionEdit` and 3D room/mic geometry through direct canvas manipulation while preserving `Display-isolation invariant` (#7).
8. **Potential regression risks**: UI gesture regressions (`SC-EDIT-02`) or display-isolation violations (`V08`).
9. **Measurable completion criteria**: Headless GPUI gesture/undo/display-isolation tests + physical GPU window verification (`V16`) pass with zero audio hash drift on display-only interactions.
10. **Relevant Bible requirement identifiers**: `SC-EDIT-02`, `SC-PERF-01`, `SC-PLATFORM-01`.
11. **Dependencies on other development objectives**: `RD-PLAT-001`, `SC-ACOUSTIC-01`.

#### `RD-MUSIC-001` — Deferred `Profile A1` Automatic Pitch Placement & `Note Consistency` Musical Expansion
1. **Persistent tracking identifier**: `RD-MUSIC-001`
2. **Supporting evidence or research rationale**: `Profile A1` (`PitchPlacementMode::On`) and separate default-OFF `Note Consistency` (`35%` user-strength retention verified) already lift GuitarSet `K=4` multi-pitch (`04_Jazz1` `0.7536 -> 0.7794`, `00_BN1` `0.5873 -> 0.6129`) and `male10` vibrato coverage (`0.8487 -> 0.8542`). Directive Sections 13, 15, and 17 prohibit expanding `A1` or `Note Consistency` until neutral `A0` (`PitchPlacementMode::Off`) satisfies `SC-ACOUSTIC-01`.
3. **Current implementation status & `SC-GOV-05` class**: `Implemented` (baseline `A1`/`NoteConsistency`) / `Deferred` (expansion) · `Deferred development`.
4. **Affected components**: `spectracraft-mono/src/reperform.rs` (`PitchInterpretationConfig`), `apps/spectracraft-gpui/src/inspector.rs`.
5. **Development priority**: `P3` (Deferred per Section 17).
6. **Implementation prerequisites**: `SC-ACOUSTIC-01` neutral `A0` qualification complete (`RD-ACOUSTIC-001`, `RD-ACOUSTIC-002`, `RD-POLY-001`).
7. **Expected engineering benefit**: Optional temperament-aware intonation assistance, vibrato-center stabilization, and phrase key-context hints strictly layered on top of verified neutral `A0` evidence without mutating `ReferenceShape`.
8. **Potential regression risks**: Must never alter `A0` default behavior or mask `A0` fundamental/octave errors (`SC-ACOUSTIC-01` Rule 10).
9. **Measurable completion criteria**: `A0` remains default and unchanged (`100%` bit-identical `A0` hashes), `evidence_sha256` remains invariant (`V05`), and `A1` demonstrates positive delta on held-out expressive recordings + `V18` listening review.
10. **Relevant Bible requirement identifiers**: `SC-ACOUSTIC-01`, `SC-GOV-01`, `SC-STATE-01`.
11. **Dependencies on other development objectives**: `SC-ACOUSTIC-01`.

#### `RD-CAPTURE-001` — Deferred Stage 3 Source-Radiation Directivity & Stage 4 Biot-JCA Porous / Late-Field Refinements
1. **Persistent tracking identifier**: `RD-CAPTURE-001`
2. **Supporting evidence or research rationale**: Stages 3 and 4 already enforce exact `343.0 m/s` propagation delay, inverse-distance attenuation, 972-mic archive profiles, 32 surface materials, no-double-application `CaptureContext`, and complete `HouseholderFdn` tail drainage (`F15`, `SC-DSP-02`, `SC-DSP-03`). Frequency-dependent instrument radiation patterns and measured Biot-JCA porous absorber extensions remain future capture enhancements explicitly deferred during Stage 1 acoustic qualification (Directive Section 17).
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Deferred development`.
4. **Affected components**: `spectracraft-mono/src/{capture.rs,acoustics_physics.rs,studio_catalog.rs}`.
5. **Development priority**: `P3` (Deferred per Section 17).
6. **Implementation prerequisites**: `SC-ACOUSTIC-01` dry foundation complete; manufacturer/standard provenance verified (`SPECTRACRAFT_BIBLE.md` §06 — never invent Biot-JCA parameters).
7. **Expected engineering benefit**: Higher-accuracy off-axis instrument radiation in multi-mic studio setups while keeping Stage 1 dry synthesis 100% capture-free.
8. **Potential regression risks**: Must preserve Stage 3/4 bypass bit-identity (`V09`) and neutral direct-path `0.1 dB` / `1 sample` acceptance fixture (`SC-DSP-02`).
9. **Measurable completion criteria**: Neutral direct-path fixture (`SC-DSP-02`), `capture_tail` (`SC-DSP-03`), and `V09` bypass identity pass with documented published acoustic provenance.
10. **Relevant Bible requirement identifiers**: `SC-DSP-02`, `SC-DSP-03`, `SC-DSP-05`.
11. **Dependencies on other development objectives**: `SC-ACOUSTIC-01`.

#### `RD-PKG-001` — Deferred Native Desktop Installers, Signed Android/iOS Mobile Bundles & External DAW SDK Wrappers
1. **Persistent tracking identifier**: `RD-PKG-001`
2. **Supporting evidence or research rationale**: `spectracraft-gpui` (desktop), `src-tauri` (Android/iOS mobile IPC), and `spectracraft-mono --features plugin-ffi` (`include/spectracraft_plugin.h`) compile and pass Rust unit/isolation gates, while signed OS installers (`.msi`/`.dmg`/`.deb`), signed `tauri android build` / `tauri ios build` bundles, and external VST3/AU/AAX/CLAP C/C++ wrapper binaries remain unbuilt/unverified (`V16`, `V17`) and deferred per Directive Section 17.
3. **Current implementation status & `SC-GOV-05` class**: `Deferred` · `Deferred development`.
4. **Affected components**: `apps/spectracraft-gpui/`, `src-tauri/`, `spectracraft-mono/src/plugin_host.rs`, `.github/workflows/desktop-ci.yml`.
5. **Development priority**: `P3` (Deferred per Section 17).
6. **Implementation prerequisites**: `SC-ACOUSTIC-01` qualification, `RD-PLAT-001` Windows GPUI fix, `RD-DEP-001` advisory closure, platform signing credentials, and target OS/mobile SDK hosts.
7. **Expected engineering benefit**: Delivers installable standalone native executables and DAW plugins verified end-to-end under `SC-PLATFORM-02`.
8. **Potential regression risks**: Packaging scripts must never reintroduce web/Node/Express runtime dependencies (`SC-PLATFORM-01`) or bundle restricted third-party audio corpora (`SC-EVIDENCE-01`).
9. **Measurable completion criteria**: Clean-machine install/launch/import/regen/edit/save/reopen/play/export passes on each claimed OS/architecture (`SC-PLATFORM-02`) and external DAW hosts load `plugin-ffi` without UI crate leakage.
10. **Relevant Bible requirement identifiers**: `SC-PLATFORM-01`, `SC-PLATFORM-02`, `SC-VERIFY-01`, `SC-WORKSPACE-01`.
11. **Dependencies on other development objectives**: `SC-ACOUSTIC-01`, `RD-PLAT-001`, `RD-DEP-001`, `RD-VERIFY-001`.

#### `RD-VERIFY-001` — Physical GPU/Audio Hardware Validation (`V16`/`V17`) & Blind Human Listening Qualification (`V18`)
1. **Persistent tracking identifier**: `RD-VERIFY-001`
2. **Supporting evidence or research rationale**: Automated headless Linux/macOS CI and signal metrics (`LUFS`, `F0`, `envelope_correlation`, `v2`/`v3` multi-pitch) cannot substitute for physical GPU window rendering, native OS file dialogs, real ALSA/CoreAudio/WASAPI/AAudio/CoreAudio-iOS hardware playback (`V16`/`V17`), or revision-bound human raw + gain-matched listening approval (`V18`, `SC-GOV-03`, `SC-GOV-04`).
3. **Current implementation status & `SC-GOV-05` class**: `Blocked` (requires physical hardware & human engineer review) · `Mandatory requirement`.
4. **Affected components**: `apps/spectracraft-gpui/`, `src-tauri/`, `docs/audio-integration/{STATUS.json,VERIFICATION_MATRIX.md}`, `AUDIT_PROGRESS.md`.
5. **Development priority**: `P1` (Required release gate after automated `SC-ACOUSTIC-01` & `RD-PLAT-001` gates turn green).
6. **Implementation prerequisites**: Green automated qualification (`V14`) and native desktop/mobile builds (`RD-PLAT-001`, `RD-PKG-001`) with preserved rendered-audio archives (`SC-EVIDENCE-01`).
7. **Expected engineering benefit**: Confirms real-world acoustic naturalness (attack transients, vibrato, double-stops, decay tails, absence of metallic/phasiness artifacts) and hardware responsiveness before any release-readiness claim.
8. **Potential regression risks**: Never mark `Candidate` outputs `ApprovedByHuman` or `V18 = PASS` from numerical scores alone (`SC-GOV-03`, `SC-GOV-04`).
9. **Measurable completion criteria**: Explicit human listening sign-off bound to exact `dry.sha256` digests across all claimed source families (`V18 = PASS`) plus physical desktop/mobile hardware smoke logs (`V16 = PASS`, `V17 = PASS`).
10. **Relevant Bible requirement identifiers**: `SC-GOV-03`, `SC-GOV-04`, `SC-PLATFORM-02`, `SC-VERIFY-04`.
11. **Dependencies on other development objectives**: `RD-ACOUSTIC-001`, `RD-POLY-001`, `RD-PLAT-001`, `RD-PKG-001`.

---

## 3. Acoustic Research Charter Workstreams (`B1`–`B11` · `docs/research/ACOUSTIC_RESEARCH_CHARTER.md`)

#### `RD-RESEARCH-001` — Blind Multi-Event Cue Replay & Controlled Four-Way Attribution (First Milestone)
1. **Persistent tracking identifier**: `RD-RESEARCH-001`
2. **Supporting evidence or research rationale**: `auto-reconstruct` writes a `DynamicPerformanceBundle` and renders in memory while `render-cues` reads only a single `DynamicHarmonicProfile`; the 17-case Rev 22 real baseline (`rev23-real-first-attempt-rev22.json`, medians `5.046` vs `14.944 dB`) changed both harmonic motion and texture simultaneously and supplied nominal `--f0` and script-derived boundaries.
3. **Current implementation status & `SC-GOV-05` class**: `In Progress` (Cycle 1 deterministic bundle replay active; real CC-BY-4.0 rerun blocked on missing `/tmp/spectracraft-corpus/`) · `Research hypothesis` & `Development recommendation`.
4. **Affected components**: `spectracraft-mono/src/measured_harmonics.rs`, `spectracraft-mono/src/bin/spectracraft-qa.rs`, `docs/research/EXPERIMENT_REGISTRY.json`.
5. **Development priority**: `P0` (First experimental engineering milestone after Part A, strictly isolated from Rev 19 production defaults).
6. **Implementation prerequisites**: Part A documentation imprint & doc verifier green; Rust toolchain (`rustc 1.100.0`).
7. **Expected engineering benefit**: Proves whether a fresh process given only a saved source-free bundle reproduces multi-event audio bit-identically and isolates harmonic motion vs texture vs interaction via controlled 4-way tests.
8. **Potential regression risks**: None to Rev 19 production defaults if kept strictly inside opt-in `measured_harmonics` CLI; bundle parser must validate bounds before allocation.
9. **Measurable completion criteria**: Validated `render-bundle` CLI passes invalid/empty/single/multi-event/silence tests; fresh-process replay matches bit-identically on deterministic string fixture; on approved clean strings (once corpus returns), blind vs assisted & controlled 4-way (`static/dynamic × texture off/on`) and `tinysol_violin_g3_mf` centroid/regime diagnostics are recorded without filename tuning.
10. **Relevant Bible requirement identifiers**: `B1`, `B2`, `B3`, `B5`, `B8`, `B10`, `B11`, `SC-DSP-01`, `SC-VALIDATE-01`.
11. **Dependencies on other development objectives**: `RD-STRINGS-01` (completed), approved CC-BY-4.0 corpus re-acquisition for real-recording steps.

#### `RD-RESEARCH-002` — Mathematical Controls & Stochastic Spectral Variance Verification
1. **Persistent tracking identifier**: `RD-RESEARCH-002`
2. **Supporting evidence or research rationale**: Part C identifies five controls: triangular pluck nulls (`sin(nπp)/n²`), linear ambiguity (`Y(f)=E(f)B(f)R(f)+N(f)`), cross-band envelope motion vs static magnitude, exponential-power Rayleigh/log variance (`π²/6` ≈ `5.57 dB` σ / `7.88 dB` RMS diff), and dynamic synthesis energy conservation (`m x'' + b x' + k x = F(t)`).
3. **Current implementation status & `SC-GOV-05` class**: `Pending` (external 100-trial demo not yet replicated locally) · `Research hypothesis`.
4. **Affected components**: `docs/research/ACOUSTIC_RESEARCH_CHARTER.md`, `docs/research/EXPERIMENT_REGISTRY.json`, future `docs/research/STOCHASTIC_SPECTRAL_VARIANCE.md` & `MATHEMATICAL_DERIVATIONS.md`.
5. **Development priority**: `P2`.
6. **Implementation prerequisites**: `RD-RESEARCH-001` baseline replay complete.
7. **Expected engineering benefit**: Separates genuine harmonic/texture errors from stochastic realization noise and documents fundamental waveform-only identifiability limits.
8. **Potential regression risks**: Never convert pilot numbers into hard-coded pass thresholds or filename exceptions.
9. **Measurable completion criteria**: Local reproducible verification across seeds, windows, noise colors, durations, and blind vs known-rate modulation searches recorded with negative cases.
10. **Relevant Bible requirement identifiers**: `B5`, `B6`, `B8`.
11. **Dependencies on other development objectives**: `RD-RESEARCH-001`.

#### `RD-RESEARCH-003` — Independent Guitar Study Replication & Damage-Localization Controls
1. **Persistent tracking identifier**: `RD-RESEARCH-003`
2. **Supporting evidence or research rationale**: External Python pilot on `ZulfadhliM/electric-guitar-samples` (240 WAVs, 1 guitar) reported pluck-position matching (`67/144` ideal vs `113/144` peer), natural-dip false alarms (`8.6%` physics-aware vs `57.7%` typical-level), and blind vs `±50 ms` marker localization on 96 files; companion PDFs/zips are absent locally.
3. **Current implementation status & `SC-GOV-05` class**: `Pending` (external pilot only; NOT replicated locally) · `Research hypothesis`.
4. **Affected components**: Future isolated research scripts & `docs/research/EXPERIMENT_REGISTRY.json`.
5. **Development priority**: `P2`.
6. **Implementation prerequisites**: Approved dataset acquisition with verified hashes and inspection of any supplied companion scripts before execution.
7. **Expected engineering benefit**: Separates genuine damage detection from natural pluck nulls and quantifies harms/benefits of blind vs offset vs user-marked repair searches.
8. **Potential regression risks**: Single-guitar data must not be treated as cross-instrument proof; audio-reusing comparators cannot establish source-free repair.
9. **Measurable completion criteria**: Controlled baseline + paired blind / accurate / offset / sham / user-marked benchmark reporting false alarms/clip & /min, missed events, wrong locations, healthy-region damage, and separate cue-only repair quality.
10. **Relevant Bible requirement identifiers**: `B1`, `B6`, `B7`, `B8`, `B9`.
11. **Dependencies on other development objectives**: `RD-RESEARCH-001`.

#### `RD-RESEARCH-004` — Forward Physical-Gesture Prediction Experiments
1. **Persistent tracking identifier**: `RD-RESEARCH-004`
2. **Supporting evidence or research rationale**: Answering Research Question 2 (*Prediction*): predict audible changes before hearing a new recording when varying pluck location, bow motion, excitation strength, damping, or material one variable at a time; check Pàmies-Vilà cello sync (`rev23-pamies-vila-kinematics.json` keeps human/robot separate; force/tilt/friction unknown).
3. **Current implementation status & `SC-GOV-05` class**: `Not Started` · `Deferred development` & `Research hypothesis`.
4. **Affected components**: `docs/research/ACOUSTIC_RESEARCH_CHARTER.md`, `docs/research/EXPERIMENT_REGISTRY.json` (kept strictly outside production defaults).
5. **Development priority**: `P3`.
6. **Implementation prerequisites**: `RD-RESEARCH-001` complete; verified synchronization and provenance for physical measurements.
7. **Expected engineering benefit**: Tests true causal acoustic generalization rather than descriptive curve fitting.
8. **Potential regression risks**: Equating marker position with force or overfitting one instrument/sensor.
9. **Measurable completion criteria**: Frozen pre-reveal predictions (direction, magnitude, uncertainty) compared against simpler templates across held-out sensors/players/instruments.
10. **Relevant Bible requirement identifiers**: `B4`, `B6`, `B8`, `B9`.
11. **Dependencies on other development objectives**: `RD-RESEARCH-001`, `RD-RESEARCH-002`.

#### `RD-RESEARCH-005` — Blank-Session Original Sound Creation & Gesture Transfer
1. **Persistent tracking identifier**: `RD-RESEARCH-005`
2. **Supporting evidence or research rationale**: Answering Research Question 3 (*Creation*): design an original physically specified resonator/excitation/gesture with zero reference audio or saved performance cues accessible, and test the six-note 95 ms hesitation gesture transfer across melody and tempo.
3. **Current implementation status & `SC-GOV-05` class**: `Not Started` · `Deferred development`.
4. **Affected components**: Separate blank-session research experiment records (`docs/research/EXPERIMENT_REGISTRY.json`; creative variation never enters faithful reconstruction automatically).
5. **Development priority**: `P3`.
6. **Implementation prerequisites**: `RD-RESEARCH-001` complete and strict isolation from user/reference sessions.
7. **Expected engineering benefit**: Tests whether physical parameters and expressive timing gestures generalize cleanly to original sound design.
8. **Potential regression risks**: Inferring historical originality from unfamiliarity alone, or leaking creative defaults into Stage 1 faithful reconstruction.
9. **Measurable completion criteria**: Reproducible blank-session parameters, units, assumptions, original score, seed, rendered examples, body-vs-gesture swap matrix, fixed-ms vs beat-relative timing test, and separate listener judgments (`NOT_RUN` until collected).
10. **Relevant Bible requirement identifiers**: `B2`, `B4`, `B6`, `B8`, `B9`.
11. **Dependencies on other development objectives**: `RD-RESEARCH-001`.

#### `RD-RESEARCH-006` — Literature Review, Prior-Art Matrix, Comparative Benchmarks & Publication Records
1. **Persistent tracking identifier**: `RD-RESEARCH-006`
2. **Supporting evidence or research rationale**: Part F mandates traceable primary literature (Serra & Smith 1990, Serra 1997, McAulay & Quatieri, 1999 timbre study, 2016 adaptive quasi-harmonic, Engel et al. DDSP 2020, 2023 H+N bandwidth extension, AudioSR, inverse acoustics, modal synthesis, auditory neuroscience), isolated comparators, statistical pre-registration, and provisional publication drafting kept private.
3. **Current implementation status & `SC-GOV-05` class**: `In Progress` (`ACOUSTIC_RESEARCH_CHARTER.md` & `EXPERIMENT_REGISTRY.json` active; remaining 14 docs deferred until populated with real evidence) · `Mandatory requirement`.
4. **Affected components**: `docs/research/*`.
5. **Development priority**: `P2` (Incremental; no empty placeholder files).
6. **Implementation prerequisites**: Real bibliographic verification before adding citations (zero fabricated citations or results).
7. **Expected engineering benefit**: Grounds novelty, prior-art boundaries, statistical power, and publication claims honestly while keeping usefulness, novelty, and patentability distinct.
8. **Potential regression risks**: Empty placeholder docs or unverified citations; external disclosure without authorization.
9. **Measurable completion criteria**: Each `docs/research/*.md` file added only when substantive verified content arrives; provisional title/subtitle retained; all listener claims strictly `NOT_RUN` until collected.
10. **Relevant Bible requirement identifiers**: `B6`, `B8`, `B9`, `B10`.
11. **Dependencies on other development objectives**: Incremental alongside `RD-RESEARCH-001..005`.

---

## 4. Integrated Bible v2.0 Milestones (`M1`–`M5` · `docs/bible/`)

Verbatim companion specifications are committed under [`../bible/01_SPECTRACRAFT_BIBLE.md`](../bible/01_SPECTRACRAFT_BIBLE.md), [`../bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`](../bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md) (v3.1 with Sections 10–16, Laws 1–24, and 7-gate inequalities), [`../bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md`](../bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md), [`../bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`](../bible/04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md), [`../bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`](../bible/05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md), [`../bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md`](../bible/06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md), and [`../bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md`](../bible/07_SPECTRACRAFT_STUDY9_REAL_SAMPLE_LIBRARY_WOOD_VS_KEYBOARD.md) (`00_MASTER_PROMPT_V2.md` and `00_MASTER_PROMPT_V3.md` archived verbatim alongside them). Track A (`spectracraft-mono`, `SOURCE-SHA256.json` **`72/72`**, historical `70/70` predates `baseline_repeatability.rs` and `measured_harmonics.rs`) remains strictly isolated from Track B (`research/spectracraft-causal-lab/`). Studies 1–5 (`03`), Study 6 (`04`, `spectracraft_frontier_lab.py`, **Laws 8–10**), Study 7 (`05`, `spectracraft_study7_lab.py`, **Laws 11–14**; archived verbatim with undefined `INTER_DIR` `NameError` noted on line 19), Study 8 (`06`, `spectracraft_study8_sonority_lab.py`, **Laws 15–17**), and Study 9 (`07`, `spectracraft_study9_real_samples_lab.py`, **Laws 20–22**) are **external independent Python benchmarks pending local replication**; pure-stdlib math proofs (`verify_laws_8_9_10.py`, `verify_study7_laws_11_14.py`, `verify_study8_sonority_laws_15_to_17.py`, `verify_study9_real_samples_laws_20_to_22.py`, `verify_vector_engine_laws_18_to_24.py`) and isolated Rust modules (`src/frontier.rs`, `src/passivity.rs`, `src/pipeline.rs`, `src/study7.rs`, `src/study8.rs`, `src/study9.rs`, `src/vector_engine.rs`) are checked in under Track B (`rustc 1.100.0` compilation pending CI). No Track B code promotes to Track A until all `M5` gates pass.

| Milestone | Track | Scope & Key Reference | Status |
| :--- | :--- | :--- | :--- |
| **`M1`** | Track A | Close out Phase 1 repeatability (`baseline_repeatability`, `clippy -D warnings`, `repeat-baseline --slot all`, `72/72` manifest) without altering production DSP | Pending Rust toolchain / CI (`.github/workflows/spectracraft-mono-fast.yml`) |
| **`M2`** | Track B | Cross-mode physical consistency auditor separating `3–4 Hz` pulsation from repeated defects (`02` §4.4 & §8.4 residuals) | Isolated math prototype in `research/spectracraft-causal-lab/` |
| **`M3`** | Track B | Spectral-gating NR-erosion classifier + local phase-coherent modal inpainting (`02` §5.2 & §6) | Isolated math prototype in `research/spectracraft-causal-lab/` |
| **`M4`** | Track B | Native Rust `O(M_A + M_B)` Sherman–Morrison trapezoidal coupled-modal solver & 4-ontology workbench (`02` §8.1–8.4) | Written in `research/spectracraft-causal-lab/` (zero `.unwrap()`/`.expect()`, uncompiled pending `rustc`); Python math proofs executed |
| **`M5`** | Track B → A | Multi-guitar / room-miked (`Step S6`) generalization, blind human listening (`perceptual_fidelity`), and explicit causal ontology mode selection | `NOT_RUN` / `BLOCKED` (corpus + human listening required) |

