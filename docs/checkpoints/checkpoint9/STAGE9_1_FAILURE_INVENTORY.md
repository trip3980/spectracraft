# Checkpoint9 Stage 9.1 — Clean-Reference Baseline & Acoustic Failure Inventory

- **Milestone**: `SC-ACOUSTIC-01 — Fundamental Identification and Clean-Source Acoustic Readiness` (`Stage 9.1`)
- **Evaluated Frozen Baseline**: GitHub `main` `95df49db749ad78b98c941b8aa870cb738176fcf` (`Checkpoint8`, zero Rust edits)
- **Mode**: `A0` (`PitchPlacementMode::Off`, `StraightenMode::Off`, `NoteConsistency: false`, `instructions: None`)
- **Manifest & Criteria**:
  - `spectracraft-mono/source-qualification/clean-reference-manifest.json` (`v1.0.0`, 37 `CC BY 4.0` studio fixtures characterized **before** running SpectraCraft)
  - `spectracraft-mono/source-qualification/criteria.json` (`v1.0.0`, SHA-256 `32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96`, untouched)
- **Baseline Output Report**: `docs/checkpoints/checkpoint9/clean-reference-checkpoint8-baseline-a0.json`

---

## 1. Resolution of the `real_medley_solos_violin_track190` Mystery (`Priority 6.2`)

Direct frame-by-frame high-resolution FFT (`16384`-point Hann) and exact time-domain YIN CMNDF (`d'(τ)`) inspection of `Medley-solos-DB_training-7_5d0d926c-8cc8-56f2-fd59-e0517e3d5dee.wav` (`SHA-256 76bf0c6f33de6cf8086c92954e02316ef41df07aa78be01f986b65a319c1614b`) established the physical ground truth beyond doubt:

1. **Physical Acoustic Ground Truth**: The clip is a **two-note bowed violin perfect-fourth double-stop (`Eb5 ≈ 638.6 Hz` + `Ab5 ≈ 851.5 Hz`, exact frequency ratio `3 : 4`)**:
   - At `t = 0.55s`, the lower string `Eb5 (638.6 Hz)` enters **alone** (`mag(638 Hz) = 0.39`, `mag(1277 Hz) = 0.92`, `mag(1915 Hz) = 0.34`, while `mag(851 Hz) = 0.08`).
   - At `t = 0.75s`, the upper string `Ab5 (851.5 Hz)` bows in (`mag(851 Hz) = 0.52`, `mag(1703 Hz) = 1.67`, `mag(2554 Hz) = 0.85`).
   - Across `0.95..2.75s`, both bowed strings sustain with **independent amplitude envelopes** (e.g. at `t = 1.95s`, `851 Hz` dips `17.71 -> 4.82` while `638 Hz` rises `3.63 -> 4.28`).
   - Across the entire 2.97s clip, **`212.7 Hz`, `425.4 Hz`, `1064 Hz`, and `1489 Hz` remain at noise floor (`0.01–0.30`)** — there is zero acoustic fundamental at `212 Hz` or `425 Hz`.
2. **Two Distinct Bugs Separated**:
   - **Engine Defect (`reperform.rs`)**:
     - Between `t = 0.72..1.30s`, `extract_polyphonic_frame_pitches` drops the `638.6 Hz` secondary voice once `851.5 Hz` enters.
     - At `t = 2.75..2.85s`, when `638.6 Hz` `H1` weakens (`mag(638 Hz) = 0.19` vs `mag(1277 Hz) = 4.15`), `reperform.rs` jumps **an octave UP to `1277.3 Hz` (`2 * 638.6 Hz`)**!
   - **Monophonic Reference-Scorer Subharmonic LCM Artifact (`V1_1Checkpoint6Mono` in `source_qualification.rs`)**:
     - Because $638.6\text{ Hz} : 851.5\text{ Hz} = 3 : 4$, the sum of two sinusoids at $3 f_{\text{gcd}}$ and $4 f_{\text{gcd}}$ has exact least-common-multiple waveform period $T_{\text{LCM}} = 1 / f_{\text{gcd}} = 1 / 212.8\text{ Hz}$ (`d'(212.8 Hz) = 0.028..0.081`, `d'(425.7 Hz) = 0.054..0.127`).
     - Monophonic time-domain YIN on `original_reference.wav` therefore locked onto the **virtual Tartini difference frequency `212.8 Hz` / `425.7 Hz`** where zero spectral energy exists, causing `V2_1PitchCoverage` to report `+1201.8 cents` (`75.9%` "octave error") whenever `dry_candidate.wav` voiced `851.5 Hz` (`= 4 * 212.8 Hz`)!
   - **Clean Monophonic Studio Violin Contrast**:
     - On clean studio single-string violin notes (`clean_tinysol_violin_g3_mf` `196.7 Hz` with `H1 = 1.80%`, `clean_tinysol_violin_a4_mf` `442.4 Hz`, `clean_tinysol_violin_e5_mf` `659.3 Hz`), frozen Checkpoint8 `A0` achieved **`0.0%` octave error and `0.1–0.3 cents` MAE**, confirming that Checkpoint8's violin pitch collapse on `track190` is specifically a **weak-`H1` octave-up + `3:4` double-stop interaction**, not a single-string `BowedHighPitched` mid-register failure.

---

## 2. Confirmed Clean-Reference Engine Failures on Frozen Checkpoint8 (`A0`)

### Failure Class F1 — Octave-Up (`2 * f0`) Lock on Weak-`H1` / Strong-`H2` Studio Single Notes
- **Affected Clean Cases**:
  - `clean_tinysol_bassoon_e4_mf` (`f0 = 330.12 Hz`, `H1 power = 1.54%`, `H1 vs H2 = -18.04 dB`): `reperform.rs` locks onto **`658.6 Hz` (`2 * f0`) across `0.02..6.37s`** (`3` notes `[658.6, 333.3, 660.6]`), missing the true `330.1 Hz` fundamental across 98.7% of the note!
  - `clean_tinysol_altosax_f3_mf` (`f0 = 175.08 Hz`, `H1 power = 5.33%`, `H1 vs H2 = -6.54 dB`): jumps to **`349.8 Hz` (`2 * f0`)** on `0.06..0.14s` attack (`[349.8, 174.7]`).
- **Root Cause in `spectracraft-mono/src/reperform.rs:5312–5422`**:
  1. Linear `amp^2` energy scoring allows a dominant `H2` (`+18 dB` over `H1`) to give `2 * f0` nearly identical harmonic energy coverage while `f0` receives `odd_factor = 0.70 * 0.22 = 0.154` (`odd_ratio < 0.08`) because `H2` dominates `H1 + H3 + H5` in linear power!
  2. In `sub_octave_plausible` (`line 5412`), `sub_h1_share >= 0.015 || (!h1_significant && ...)` has a **dead `!h1_significant` branch** when evaluating `2 * f0`, because `H1(2 * f0) = H2(f0)` always has `h1_share >> 0.04`! And when `sub_h1_share` dips slightly below `0.015` during frames of `bassoon_e4_mf`, `sub_octave_plausible` returns `false`, letting `658.6 Hz` win unopposed while `yin_confidence` is hardcoded to `None`.

### Failure Class F2 — Phantom Harmonic-Partial Secondary Voices on Clean Low Single Notes
- **Affected Clean Cases**:
  - `clean_qm_piano_c2_isolated` (`f0 = 64.66 Hz`, `H1 power = 0.21%`, `H1 vs H2 = -22.25 dB`): spawns **`4` notes `[65.3, 130.5 (2*f0), 196.1 (3*f0), 65.3]`**, producing **`53.3%` rendered octave error**!
  - `clean_tinysol_contrabass_e1_mf` (`f0 = 41.91 Hz`, `H1 power = 0.28%`, `H1 vs H2 = -15.65 dB`): spawns **`2` simultaneous notes `[41.2, 82.2 (2*f0)]`**.
- **Root Cause in `spectracraft-mono/src/reperform.rs` (`extract_polyphonic_frame_pitches`)**:
  - Secondary polyphonic candidate extraction allows integer multiples (`2 * f0`, `3 * f0`) of an active low-register inharmonic/weak-`H1` primary note to survive residual subtraction when piano string stiffness (`B > 0`) shifts upper partials slightly above exact `k * f0` or when residual subtraction under-subtracts `H2`/`H3` of a weak-`H1` primary note.

### Failure Class F3 — Virtual-Subharmonic (`f_gcd`) Hallucination on Clean Polyphonic Major Triad (`L5`)
- **Affected Clean Case**:
  - `clean_pianotriad_e4_major_triad` (`E4 = 329.63 Hz`, `G#4 = 415.30 Hz`, `B4 = 493.88 Hz`, ratio `4 : 5 : 6`): spawns nonexistent virtual bass notes **`82.4 Hz` (`E2 = E4 / 4`)** across `0.28..1.60s` and **`247.8 Hz` (`B3 = B4 / 2`)** across `0.11..0.28s` (`843.9 cents` MAE)!
- **Root Cause in `spectracraft-mono/src/reperform.rs:5312–5385`**:
  - A candidate at `82.4 Hz` (`f_gcd`) sees `329.6 Hz`, `415.3 Hz`, and `493.9 Hz` at its `H4`, `H5`, and `H6` slots (`odd_ratio > 0.20` because `H5 = 415.3 Hz` is odd!), even though **`H1 (82.4 Hz) = 0`, `H2 (164.8 Hz) = 0`, and `H3 (247.2 Hz) = 0`**! A genuine acoustic note (even with a missing `H1` like `C2` piano or `E1` contrabass) still excites **`H2` and/or `H3`**, whereas a `4:5:6` chord has **zero energy in `H1..H3`** below the lowest actual chord tone (`329.6 Hz`).

### Failure Class F4 — Quiet Calibrated Studio Dynamics (`pp`, `-55 dBFS` with `>20 dB` SNR) Rejected as Silence
- **Affected Clean Case**:
  - `clean_tinysol_tuba_fs1_pp` (`f0 = 46.04 Hz`, `peak = -42.35 dBFS`, `active_rms = -55.64 dBFS`, `noise_floor = -76.87 dBFS`, `SNR = 21.23 dB`): `0` notes detected (`Dry RMS 0.000000`, `tech=FAIL`).
- **Root Cause in `spectracraft-mono/src/reperform.rs`**:
  - Fixed absolute amplitude floor (`min_frame_rms` / gate threshold) rejects coherent `21.2 dB`-SNR periodic low-register signals whose calibrated studio `pp` RMS (`0.00165`) lies below the hardcoded absolute gate while remaining `>11x` above the measured recording noise floor (`0.00014`).

### Failure Class F5 — High-Register Sustained Bowed Note Fragmentation (`1322 Hz`)
- **Affected Clean Case**:
  - `clean_tinysol_violin_e6_mf` (`f0 = 1322.23 Hz`, single 6.6s sustained bow stroke): fragmented into **`10` short note segments** (`79.4%` pitch coverage).
- **Root Cause in `spectracraft-mono/src/reperform.rs`**:
  - At `1322 Hz` (`E6`), minor bow-noise spectral-flatness fluctuations cause intermittent `OutOfTarget` / `Uncertain` frames exceeding the short gap bridge, splitting a continuous sustained note into 10 fragments.

---

## 3. Critical Diagnostic Discovery: Frame-YIN Self-Consistency Blindspot (`Priority 7 & 8`)

On `clean_tinysol_bassoon_e4_mf` (`true f0 = 330.12 Hz`), `source_qualification.rs` `contour_raw_octave_error_rate` reported `0.6%` (`2.5 cents` MAE) even though `dry_candidate.wav` rendered **`658.7 Hz` (`+1200 cents`)** for 6.35 seconds!
- **Why**: `contour` compared `mono_yin_v1_1(dry_candidate.wav)` (`658.7 Hz`) against `mono_yin_v1_1(original_reference.wav)` (`660.2 Hz`), which suffered the **exact same short-window octave-up failure** on `H1 = 1.54%`!
- **Why Pre-Characterization (`Stage 9.1`) Caught It**: Because `clean-reference-manifest.json` bound `expected_hz = 330.1235 Hz` from pre-SpectraCraft 8192-sample unrestricted YIN + 16384-pt spectral-comb characterization, `expected_events` immediately failed `clean_tinysol_bassoon_e4_mf` as `classification: "octave_error"`.
- **Mandatory Consequence for `Stage 9.3`**: Independent rendered-frequency verification (`Stage 9.3`) MUST evaluate `dry_candidate.wav` directly against the pre-characterized ground-truth acoustic F0 in `clean-references/<case_id>.json`, never relying solely on short-window frame-YIN agreement with `original_reference.wav`.
