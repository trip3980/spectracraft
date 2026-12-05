# Four-Way Evaluator & Engine Attribution Report (`record_revision: 16`)

## 1. Scope & Attribution Contract (`Priorities 4.3, 8, 9, 10`)

To prevent attributing evaluator changes to engine improvements (or vice versa), every rendered WAV comparison in this continuation was executed across the full **4-way matrix**:

1. **Old audio (`59acdba6`) / Evaluator `v1`** (`100 ms` YIN hop + `sparse_expected_peak_presence_v1` 3-window peak prominence)
2. **Old audio (`59acdba6`) / Evaluator `v2`** (`40 ms` YIN hop + `blind_time_resolved_harmonic_comb_v2` multi-pitch harmonic-comb + smooth spectral-rolloff subtraction)
3. **New audio (`record_revision: 16`) / Evaluator `v1`**
4. **New audio (`record_revision: 16`) / Evaluator `v2`**

All runs used **`PitchPlacementMode::Off` (`A0`)**, **`NoteConsistency` disabled (`false`)**, **`0` manual patches**, and untouched frozen manifests and criteria:
- `criteria.json` SHA-256: `32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96`
- `manifest.json` (`v1.2.0`) SHA-256: `3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd`
- `clean-reference-manifest.json` (`v1.0.0`) SHA-256: `994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260`
- Old audio binary: `/var/lib/spectracraft-evidence/checkpoint9-continuation/bin/spectracraft-qa-59acdba6` (built at `59acdba6bb51f5a8eac86723f30431b78b09bd95`)
- New audio binary: `/var/lib/spectracraft-evidence/checkpoint9-continuation/bin/spectracraft-qa-new` (`SHA-256: 8dfe5d4a23169ae69636d9f88179450d6fc9ebf28e99cf54fa04fa5a256b757b`)
- Machine-readable ledger: `docs/checkpoints/checkpoint9/FOUR_WAY_EVALUATOR_AND_ENGINE_ATTRIBUTION.json`

---

## 2. Corpus-Wide 4-Way Summary Tables

### 2.1 Level L1–L3 Clean-Reference Corpus (`37` cases: `36` monophonic + `1` triad)

| Metric | Old Audio (`59acdba6`) / `v1` | Old Audio (`59acdba6`) / `v2` | New Audio (`rev 16`) / `v1` | New Audio (`rev 16`) / `v2` | Attribution |
| :--- | :---: | :---: | :---: | :---: | :--- |
| Monophonic cases passing `within_50c >= 85%` & `voicing_coverage >= 70%` | `35 / 36` | `35 / 36` | `35 / 36` | `35 / 36` | Stable (`clean_tinysol_tuba_fs1_pp` `46.2 Hz` `pp` remains the sole sub-threshold monophonic clean fixture under both `v1` and `v2`). |
| Monophonic cases with `> 0%` octave or dropout failure (`v1` gate) | `2` | — | `1` | — | **Engine improvement**: `clean_qm_piano_c4_isolated` octave-down error eliminated (`1.33% -> 0.00%`) and `+17.7 dB` late-tail swell removed. |
| `clean_pianotriad_e4_major_triad` (`E4–G#4–B4`) polyphonic metric | `1.0000` (sparse 3-window peak recall) | `0.6290` (`39/62` simultaneous 3-voice frames) | `1.0000` (sparse 3-window peak recall) | `0.7419` (`46/62` simultaneous 3-voice frames) | **Both evaluator & engine**: `v2` exposes that `v1`'s `1.00` was sparse peak presence rather than continuous 3-voice overlap; the engine's `supports_triad_hold` window-scaled beat-null continuity (`reperform.rs`) genuinely raised simultaneous 3-voice coverage `+11.29%` (`E4`: `66.13% -> 74.19%`, `G#4`: `74.19% -> 85.48%`, `B4`: `80.65% -> 74.19%`, pitch displacement MAE `2.27 c -> 1.33 c`). |

### 2.2 Canonical Real-Recording & Engineering-Control Manifest (`manifest.json`, `A0`)

| Metric | Old Audio (`59acdba6`) / `v1` | Old Audio (`59acdba6`) / `v2` | New Audio (`rev 16`) / `v1` | New Audio (`rev 16`) / `v2` | Attribution |
| :--- | :---: | :---: | :---: | :---: | :--- |
| Evaluated active monophonic cases passing `within_50c >= 85%` & `voicing_coverage >= 70%` | `7 / 11` | `7 / 11` | `8 / 11` | `7 / 11` | **Engine improvement**: `real_medley_solos_flute_track161` recovered above the `85%` within-50c bar in `v1` (`75.00% -> 90.48%`, octave-down `15.0% -> 0.0%`) and surged to `84.91%` in `v2` (from `74.51%`, `0.09%` shy of `85%`). |
| Monophonic cases with octave/dropout failure (`v1`) | `6` | — | `5` | — | **Engine improvement**: `real_medley_solos_flute_track161` octave-down flips eliminated via positive YIN clean-fundamental proof (`cur_is_clean_fundamental`). |
| `spectracraft-qa` automated campaign totals (`22` manifest cases) | `pass=11, fail=2, blocked=0, not_run=9` | — | `pass=11, fail=2, blocked=0, not_run=9` | — | `11/11` engineering controls `PASS`; `2` JAMS GuitarSet solo mic fixtures remain musical `FAIL` (`04_jazz1` & `00_bn1`); `9` unannotated real recordings remain musical `NOT RUN` with `22/22` technical `PASS`. |

---

## 3. Specific Case Attributions (`Priorities 8, 9, 10`)

1. **`real_medley_solos_violin_track190` (`Medley-solos-DB`, `Eb5 ≈ 638.0 Hz` + `Ab5 ≈ 850.6 Hz` `3:4` perfect-fourth double-stop)**:
   - **Original recording diagnosis**: Blind time-resolved analysis confirms `84.91%` simultaneous `Eb5 + Ab5` double-stop energy across `[1.15..2.45 s]`; monophonic YIN on the original recording switches between `638 Hz` and `850.6 Hz` (`reference_uncertainty.high_reference_uncertainty = true`).
   - **4-way rendered attribution**: `v1` sparse peak recall is `1.00 -> 1.00`. Under `v2` (`[1.15..2.45 s]`, `31` frames), Old audio achieved `0.8710` simultaneous 2-voice coverage (`638 Hz: 1.000`, `850.6 Hz: 0.871`) with `75.45%` monophonic contour raw octave error; New audio achieves `0.7097` simultaneous 2-voice coverage (`638 Hz: 0.9677`, `850.6 Hz: 0.7097`, `0.0%` false additional voices) while reducing `spectracraft-qa` contour raw octave error from `75.45% -> 65.09%`. The `0.8710 -> 0.7097` `850.6 Hz` recall delta is an explicit, unhidden tradeoff of `cur_is_clean_fundamental` (`d_cur <= 0.14`) on frames where `638 Hz` + `850.6 Hz` phase-align momentarily.
2. **`real_medley_solos_flute_track161` (aperiodic breath turbulence near `0.5 * f0`)**:
   - **Engine improvement confirmed across all scorers**: `spectracraft-qa` `correct_reference_pitch_coverage` improved `83.02% -> 95.28%`, `contour_raw_octave_error_rate` dropped `5.79% -> 1.45%`, `envelope_correlation` improved `0.9263 -> 0.9633`, and detected fragmented note count dropped `9 -> 4`.
3. **Struck Piano, Mallet & Guitar Envelope Calibration (`clean_qm_piano_c2/c4/c5_isolated`, `ctrl_percussion_vibraphone_pitched`, `clean_guitarset_hex_g3/a3_single`)**:
   - **Engine improvement confirmed**: Calibrating non-guitar struck/plucked `level_steps` against `build_source_note_modes` via monotonic `sustain_relief` bisection (`calibrate_source_struck_level_steps`) eliminated the `+17.7 dB` late-tail piano swell while preserving atypical crescendo cues:
     - `clean_qm_piano_c4_isolated`: octave error `1.33% -> 0.00%`, `false_voicing_unvoiced_rate` `30.50% -> 1.75%`, `envelope_correlation` `0.7653 -> 0.9112`, `multi_pitch_offset_precision/recall` `0.00 -> 1.00`.
     - `clean_qm_piano_c5_isolated`: `pitched_precision` `0.50 -> 1.00` (ghost tail note eliminated), `false_voicing_unvoiced_rate` `24.16% -> 2.87%`, `envelope_correlation` `0.9411 -> 0.9975`.
     - `clean_qm_piano_c2_isolated`: `envelope_correlation` `0.5340 -> 0.8754`.
     - `ctrl_percussion_vibraphone_pitched`: `envelope_correlation` `0.9569 -> 0.9903`, `correct_reference_pitch_coverage` `98.51% -> 99.00%`.
     - `clean_guitarset_hex_g3_single`: `envelope_correlation` `0.9466 -> 0.9781` (`clean_guitarset_hex_a3_single`, routed through legacy `analyze_guitar`, retained `100.0%` pitch coverage with `envelope_correlation` `0.4549 -> 0.4421`).
4. **`clean_tinysol_violin_g3_mf` & `clean_tinysol_viola_d4_mf` (`musical_status: FAIL` in `spectracraft-qa` vs `100%` in `v1`/`v2`)**:
   - **Scorer-floor & boundary attribution (not engine pitch error)**: Both rendered WAVs have `0.0%` octave error and `100%` within-50c accuracy across active signal frames, but their studio fade-in/fade-out tails fall below `source_qualification.rs`'s frozen `-46 dBFS` `mono_yin_v1_1` RMS gate during nominal `[onset..offset]` spans (`clean-reference-boundary-uncertainty-v1.1.json`). Per governance, neither `source_qualification.rs` nor `criteria.json` was altered, so both remain honestly recorded as `musical_status: FAIL` (`12 PASS / 22 FAIL / 3 NOT RUN` on `clean-reference-manifest.json`).

---

## 4. Completely Uninspected `CC BY 4.0` Untouched-Holdout Evaluation (`Priority 10`)

Six recordings from **three performer/session provenance groups never inspected during threshold or DSP development** (`VocalSet::female2`, `VocalSet::male2`, `GuitarSet::Player_01`) were evaluated blind in `A0` (`PitchPlacementMode::Off`):

| Holdout Case ID | Provenance Group | Technical Gate | `spectracraft-qa` Ref Pitch Cov (`Old -> New`) | `spectracraft-qa` Octave Err (`Old -> New`) | `spectracraft-qa` Env Corr (`Old -> New`) | Blind `v1` Within-50c / Cov | Blind `v2` Within-50c / Cov |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `holdout_vocalset_female2_long_straight_a` | `VocalSet::female2` | `PASS` | `1.0000 -> 1.0000` | `0.00% -> 0.00%` | `0.9994 -> 0.9994` | `1.0000 / 1.0000` | `1.0000 / 1.0000` |
| `holdout_vocalset_female2_scales_straight_o` | `VocalSet::female2` | `PASS` | `1.0000 -> 1.0000` | `0.00% -> 0.00%` | `0.9981 -> 0.9981` | `1.0000 / 1.0000` | `1.0000 / 1.0000` |
| `holdout_vocalset_male2_long_straight_a` | `VocalSet::male2` | `PASS` | `0.8182 -> 0.8182` | `1.84% -> 1.84%` | `0.9906 -> 0.9906` | `0.8718 / 0.9286` | `0.9029 / 0.9626` |
| `holdout_vocalset_male2_arpeggios_straight_a` | `VocalSet::male2` | `PASS` | `0.9492 -> 0.9492` | `0.12% -> 0.12%` | `0.9847 -> 0.9847` | `0.9639 / 0.9765` | `0.9905 / 0.9633` |
| `holdout_guitarset_p01_bn2_ch3_slice` | `GuitarSet::Player_01` | `PASS` | `0.9847 -> 0.9847` | `0.00% -> 0.00%` | `0.9250 -> 0.9655` | `1.0000 / 1.0000` | `1.0000 / 1.0000` |
| `holdout_guitarset_p01_ss3_ch2_slice` | `GuitarSet::Player_01` | `PASS` | `0.9731 -> 0.9731` | `0.00% -> 0.00%` | `0.9465 -> 0.9698` | `1.0000 / 1.0000` | `1.0000 / 0.9778` |

All `6/6` uninspected holdout fixtures pass every technical invariant (`6/6 PASS`), achieve `87.18%–100.0%` (`v1`) and `90.29%–100.0%` (`v2`) within-50-cents rendered accuracy with `>= 92.86%` voicing coverage, and show direct out-of-sample `envelope_correlation` gains (`+4.05%` and `+2.33%`) on both uninspected `GuitarSet::Player_01` recordings.
