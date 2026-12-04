# Checkpoint 9 — Stage 9.3: Independent Rendered-Audio Frequency Verification (`Priority 7`)

## 1. Purpose & Independence Guarantee

Stage 9.3 verifies **actual synthesized dry audio** (`dry_candidate.wav`, `PitchPlacementMode::Off` / `A0`, zero `A1` pitch placement, zero manual note patches, zero original PCM leakage) produced by frozen Checkpoint8 (`95df49db749ad78b98c941b8aa870cb738176fcf`) versus Checkpoint9 (`spectracraft-mono/src/reperform.rs`) across all **37 pre-characterized `CC BY 4.0` clean studio reference fixtures** plus historical `real_medley_solos_violin_track190`.

- **Independent Verifier**: `scripts/verify-rendered-frequencies.py` (pure-Python RIFF WAV reader + exact O(N log N) Wiener-Khinchin YIN CMNDF on ~14.7 kHz downsampled rendered audio + 16,384-point Hann FFT harmonic-prominence polyphonic verifier).
- **Zero Cue-Packet Dependency**: Reads only `dry_candidate.wav`, original reference WAV (for SHA-256 non-identity check and 20 ms log-RMS envelope correlation), and the pre-SpectraCraft acoustic characterizations in `spectracraft-mono/source-qualification/clean-references/<case_id>.json`.
- **Machine-Readable Artifact**: `docs/checkpoints/checkpoint9/clean-reference-rendered-frequency-comparison.json`.

---

## 2. Corpus-Wide Quantitative Attribution (`Checkpoint8 A0` -> `Checkpoint9 A0`)

| Metric (Independent Rendered `dry_candidate.wav` Analysis) | Frozen Checkpoint8 (`A0`) | Checkpoint9 (`A0`) | Attribution |
|---|---:|---:|---|
| Total clean studio reference cases evaluated | `37` (`36` monophonic + `1` triad) | `37` (`36` monophonic + `1` triad) | Identical manifest & WAVs |
| Monophonic cases passing `within_50c >= 85%` AND `voicing_coverage >= 70%` | `32 / 36` (`88.9%`) | **`35 / 36` (`97.2%`)** (`36/36` have median error `<= 47c` & coverage `>= 88.9%`) | `+3` clean studio fixtures recovered |
| Monophonic cases with `> 2%` octave/harmonic error OR `< 25%` voicing coverage | `4` (`bassoon_e4_mf`, `piano_c2`, `tuba_fs1_pp`, `contrabass_e1_mf`) | `1` (`piano_c4` `0.8s` decay tail `1/7` frame `H2` dominance; median error `+13.15c`) | `4/4` primary octave/dropout failures resolved |
| Polyphonic chord (`clean_pianotriad_e4_major_triad`, `E4+G#4+B4`) rendered voice recall | `1.000` (with spurious `247.8 Hz` & `82.4 Hz` virtual subharmonics in cues) | **`1.000`** (`[+2.36c, -1.11c, +0.90c]`; `247.8 Hz` & `82.4 Hz` eliminated) | Clean 3-voice harmonic ownership |
| `real_medley_solos_violin_track190` (`638.0 + 850.6 Hz` `3:4` bowed double-stop) | Intermittent `636 Hz` + `1277.2 Hz` octave jump | **Continuous `637..639 Hz` (`str=0`) + `848..850 Hz` (`str=1`)** (`[-0.21c, -5.57c]`, recall `1.000`) | Resolved `3:4` double-stop `H2` jump & `f0/3` virtual subharmonic |
| Non-zero PCM & `dry_sha256 != orig_sha256` (source-free synthesis) | `37 / 37` | **`37 / 37`** | Preserved `SC-INV-03` |
| VocalSet clean human singing (`3 / 3` cases) | `med = +1.47c, +0.51c, +0.51c` | **`med = +1.47c, +0.51c, +0.51c` (`0.00c` delta)** | Zero `voice_model.rs` regression |

---

## 3. Key Per-Fixture Rendered-Frequency Proofs

| Case ID | True Acoustic F0 | C8 `dry_candidate.wav` Median Signed Error | C8 Octave/Harm Error | C8 Voicing Cov | C9 `dry_candidate.wav` Median Signed Error | C9 Octave/Harm Error | C9 Voicing Cov | Physical Root Cause Resolved |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `clean_tinysol_bassoon_e4_mf` | `330.07 Hz` | **`+1199.25 c`** (`660 Hz`) | `100.0%` | `100.0%` | **`-4.42 c`** (`329.3 Hz`) | **`0.0%`** | `100.0%` | Weak `H1` (`1.54%` power) vs dominant `H2` (`54%`): compressed `amp^0.60` salience + sub-octave `H1 + odd half-harmonic` guard |
| `clean_qm_piano_c2_isolated` | `64.66 Hz` (`C2`) | **`+1223.77 c`** (`131/196 Hz`) | `52.6%` | `95.0%` | **`+25.14 c`** (`65.4 Hz`) | **`0.0%`** | `95.0%` | Stiff-string inharmonicity (`f_h = h*f0*sqrt(1+B*h^2)`) + `k=1..=16` polyphonic harmonic-ownership exclusion |
| `clean_tinysol_tuba_fs1_pp` | `46.04 Hz` (`F#1`, `-54.8 dBFS`) | **`None` (silent)** | `0.0%` (unvoiced) | **`0.0%`** | **`+13.89 c`** (`46.4 Hz`) | **`0.0%`** | **`88.9%`** | 1st-percentile studio noise-floor gate + low-register YIN odd-period confirmation (`d'(T0)<=0.14`, `d'(T0/2)>=0.38`) |
| `clean_tinysol_contrabass_e1_mf` | `42.25 Hz` (`E1`) | `-32.28 c` | `4.9%` | `98.8%` | **`-32.35 c`** (`41.2 Hz`) | **`0.0%`** | **`100.0%`** | Eliminated `82.2 Hz` (`2*f0`) onset/release octave split |
| `clean_tinysol_violin_e6_mf` | `1316.9 Hz` (`E6`) | `+7.28 c` (`10` fragments) | `1.6%` | `96.9%` | **`+9.16 c`** (`2` notes) | **`0.0%`** | **`100.0%`** | Unified coherent tonal gap bridge (`<= 6` frames) eliminated bow-change fragmentation |
| `clean_tinysol_altosax_f3_mf` | `174.9 Hz` (`F3`) | `-3.33 c` (`[349.8, 174.7]` cues) | `0.0%` (post-attack) | `100.0%` | **`-3.31 c`** (`[174.7]` single note) | **`0.0%`** | **`100.0%`** | Eliminated `+1200c` (`349.8 Hz`) attack octave jump (`musical_status: FAIL -> PASS`) |

---

## 4. `real_medley_solos_violin_track190` Acoustic Resolution Proof

Direct 16,384-point Hann FFT inspection of the upstream `Medley-solos-DB` WAV (`t = 0.85s, 1.35s, 2.20s`) proved that `violin_track190` is a **simultaneous `3:4` bowed double-stop (`Eb5 ≈ 638.0 Hz` with harmonics `635, 1271, 1906, 2541, 3165 Hz` + `Ab5 ≈ 850.6 Hz` with harmonics `851, 1690, 2541, 3381 Hz`)**, with **zero spectral energy** at `212.6 Hz` (`GCD`) or `425.3 Hz`.

- Monophonic time-domain YIN (`mono_yin_v1_1` in `source_qualification.rs`) inherently locks onto the `3:4` waveform's `212.6 Hz` / `425.3 Hz` common period on `original_reference.wav`, explaining why monophonic `contour_raw_octave_error_rate` is non-zero whenever a renderer accurately synthesizes `638 + 851 Hz`.
- Independent polyphonic spectral verification of Checkpoint9's rendered `dry_candidate.wav` confirms **both true fundamentals (`638.0 Hz` at `-0.21 cents` and `850.6 Hz` at `-5.57 cents`, recall `1.000`)** are synthesized simultaneously across the sustained double-stop without `282 Hz` (`f0/3`) virtual subharmonics.
