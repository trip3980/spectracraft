# Checkpoint9 Clean-Source Reference Acquisition & Independent Acoustic Characterization Ledger

- **Milestone**: `SC-ACOUSTIC-01 — Fundamental Identification and Clean-Source Acoustic Readiness` (`Stage 9.1`)
- **Ordering Proof**: Generated strictly via pure-Python independent signal analysis (`scripts/characterize-clean-reference-corpus.py`) **before** any SpectraCraft binary inspected the clean-reference corpus.
- **Licensing Verification**: 100% `CC BY 4.0` (`Zenodo 3685367` TinySOL v6.0, `Zenodo 3242149` QMUL Disklavier Grand Piano, `Zenodo 5217057` Audio Piano Triad Dataset, `Zenodo 3371780` GuitarSet Debleeded Hex Pickup, `Zenodo 1442513` VocalSet Long Tones & Scales). `CC-BY-NC-*` datasets (`IDMT-SMT-*`, `MAPS`) were explicitly excluded.
- **Audio Redistribution Policy**: Zero third-party WAV files are committed to Git or bundled into source/evidence tarballs; exact upstream publisher checksums and runnable WAV SHA-256 hashes are bound in `spectracraft-mono/source-qualification/clean-reference-manifest.json` (`v1.0.0`) and reproducible via `python3 scripts/reacquire-clean-reference-corpus.py`.

## Characterized Clean Fixtures (`37` cases across `L1–L5`)

| Case ID | Level | Family | SR / Format | Dur | Est. SNR (dB) | Clips | Indep. Ref F0 (Hz) | H1 Power % | H1 vs H2 | WAV SHA-256 |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `clean_tinysol_violin_g3_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `8.47s` | `51.9` | `0` | `196.67` | `1.80%` | `-13.4 dB` | `a4301049afa5…` |
| `clean_tinysol_violin_a4_mf` | `L1` | Strings — Bowed | `44100` / `PCM16` | `7.98s` | `55.5` | `0` | `442.44` | `78.71%` | `+8.3 dB` | `827ee29efe97…` |
| `clean_tinysol_violin_e5_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `8.24s` | `54.1` | `0` | `659.30` | `10.70%` | `+5.5 dB` | `9bae0cea918f…` |
| `clean_tinysol_violin_e6_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `7.71s` | `51.9` | `0` | `1322.23` | `22.45%` | `-3.0 dB` | `2a54e69bcb6e…` |
| `clean_tinysol_viola_c3_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `8.09s` | `52.4` | `0` | `130.69` | `0.09%` | `-26.5 dB` | `be78ebc6a3c0…` |
| `clean_tinysol_viola_d4_mf` | `L1` | Strings — Bowed | `44100` / `PCM16` | `9.50s` | `50.5` | `0` | `293.05` | `60.68%` | `+10.0 dB` | `2711118b8a7c…` |
| `clean_tinysol_cello_c2_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `8.44s` | `59.5` | `0` | `65.31` | `1.10%` | `-7.6 dB` | `3affd966fc9c…` |
| `clean_tinysol_cello_c3_mf` | `L1` | Strings — Bowed | `44100` / `PCM16` | `8.98s` | `57.0` | `0` | `129.67` | `33.79%` | `-1.0 dB` | `fbc1f8884247…` |
| `clean_tinysol_cello_c4_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `8.97s` | `57.3` | `0` | `261.72` | `9.41%` | `-5.7 dB` | `70f6876d1189…` |
| `clean_tinysol_contrabass_e1_mf` | `L2` | Strings — Bowed | `44100` / `PCM16` | `12.14s` | `64.3` | `0` | `41.94` | `0.28%` | `-22.9 dB` | `b50312a7e719…` |
| `clean_tinysol_contrabass_e2_mf` | `L1` | Strings — Bowed | `44100` / `PCM16` | `7.03s` | `60.9` | `0` | `84.50` | `84.30%` | `+10.8 dB` | `023b869f1661…` |
| `clean_tinysol_flute_c4_pp` | `L2` | Winds — Woodwinds | `44100` / `PCM16` | `6.44s` | `40.5` | `0` | `259.87` | `94.90%` | `+16.3 dB` | `ad38d320d2a3…` |
| `clean_tinysol_flute_c5_pp` | `L1` | Winds — Woodwinds | `44100` / `PCM16` | `6.27s` | `18.8` | `0` | `527.36` | `92.24%` | `+15.7 dB` | `fc6b9337882d…` |
| `clean_tinysol_flute_e6_pp` | `L2` | Winds — Woodwinds | `44100` / `PCM16` | `6.64s` | `41.7` | `0` | `1321.43` | `99.85%` | `+29.1 dB` | `d070ee0a030b…` |
| `clean_tinysol_clarinet_f3_mf` | `L2` | Winds — Woodwinds | `44100` / `PCM16` | `7.22s` | `28.1` | `0` | `174.31` | `51.20%` | `+28.3 dB` | `63da481aff8c…` |
| `clean_tinysol_clarinet_a5_mf` | `L2` | Winds — Woodwinds | `44100` / `PCM16` | `6.76s` | `47.1` | `0` | `880.17` | `51.89%` | `+0.6 dB` | `fd6a173ac766…` |
| `clean_tinysol_oboe_a4_mf` | `L1` | Winds — Woodwinds | `44100` / `PCM16` | `6.76s` | `57.4` | `0` | `438.51` | `2.76%` | `-6.3 dB` | `3090ef5d5abb…` |
| `clean_tinysol_bassoon_c2_mf` | `L2` | Winds — Woodwinds | `44100` / `PCM16` | `5.79s` | `16.0` | `0` | `65.29` | `2.21%` | `-0.9 dB` | `305a3324d320…` |
| `clean_tinysol_bassoon_e4_mf` | `L1` | Winds — Woodwinds | `44100` / `PCM16` | `6.71s` | `47.8` | `0` | `330.07` | `1.54%` | `-18.0 dB` | `952b769876fd…` |
| `clean_tinysol_altosax_f3_mf` | `L1` | Winds — Woodwinds | `44100` / `PCM16` | `8.04s` | `53.8` | `0` | `175.08` | `5.33%` | `-6.5 dB` | `54bdac87bd65…` |
| `clean_tinysol_trumpet_g4_ff` | `L1` | Winds — Brass | `44100` / `PCM16` | `6.16s` | `61.9` | `0` | `392.85` | `9.55%` | `-2.0 dB` | `dce3e949772d…` |
| `clean_tinysol_horn_f2_mf` | `L2` | Winds — Brass | `44100` / `PCM16` | `6.09s` | `26.9` | `0` | `87.82` | `1.75%` | `-6.7 dB` | `284d76810b5a…` |
| `clean_tinysol_horn_f4_mf` | `L1` | Winds — Brass | `44100` / `PCM16` | `6.10s` | `20.6` | `0` | `346.62` | `77.47%` | `+5.7 dB` | `c9b063de740c…` |
| `clean_tinysol_trombone_cs3_mf` | `L1` | Winds — Brass | `44100` / `PCM16` | `5.71s` | `43.7` | `0` | `139.30` | `2.93%` | `-1.6 dB` | `a4a8303dde48…` |
| `clean_tinysol_tuba_fs1_pp` | `L2` | Winds — Brass | `44100` / `PCM16` | `3.05s` | `21.2` | `0` | `46.04` | `0.24%` | `-20.7 dB` | `49f7346ffdf5…` |
| `clean_tinysol_tuba_f3_mf` | `L1` | Winds — Brass | `44100` / `PCM16` | `3.70s` | `47.9` | `0` | `174.98` | `38.21%` | `-1.3 dB` | `58e4b6402d98…` |
| `clean_tinysol_accordion_c3_mf` | `L2` | Keyboards & Free-Reed | `44100` / `PCM16` | `5.97s` | `54.4` | `0` | `131.01` | `1.65%` | `-5.3 dB` | `8104a1b94189…` |
| `clean_tinysol_accordion_a4_mf` | `L1` | Keyboards & Free-Reed | `44100` / `PCM16` | `6.60s` | `52.2` | `0` | `441.53` | `25.12%` | `-2.1 dB` | `86d7b1767461…` |
| `clean_qm_piano_c2_isolated` | `L2` | Keyboards & Free-Reed | `44100` / `PCM16` | `5.00s` | `51.8` | `0` | `64.66` | `0.21%` | `-23.3 dB` | `b580c1376195…` |
| `clean_qm_piano_c4_isolated` | `L1` | Keyboards & Free-Reed | `44100` / `PCM16` | `5.00s` | `49.5` | `0` | `262.14` | `15.46%` | `-3.6 dB` | `8eddcdabda20…` |
| `clean_qm_piano_c5_isolated` | `L2` | Keyboards & Free-Reed | `44100` / `PCM16` | `5.00s` | `56.0` | `0` | `525.15` | `87.06%` | `+22.0 dB` | `2a6b503c7a8c…` |
| `clean_pianotriad_e4_major_triad` | `L5` | Keyboards & Free-Reed | `16000` / `PCM16` | `4.00s` | `63.7` | `0` | `329.6,415.3,493.9` | `n/a` | `n/a` | `94de1b2176da…` |
| `clean_guitarset_hex_g3_single` | `L1` | Strings — Plucked & Fretted | `44100` / `PCM16` | `1.40s` | `19.9` | `0` | `196.79` | `2.76%` | `-13.4 dB` | `2b8acc0262a6…` |
| `clean_guitarset_hex_a3_single` | `L1` | Strings — Plucked & Fretted | `44100` / `PCM16` | `1.48s` | `19.4` | `0` | `220.22` | `64.24%` | `+3.0 dB` | `e34850d90910…` |
| `clean_vocalset_female9_long_straight_a` | `L3` | Female | `44100` / `PCM16` | `7.01s` | `50.2` | `0` | `265.03..1080.56` | `n/a` | `n/a` | `e6d393abeb0d…` |
| `clean_vocalset_male4_long_pp_a` | `L3` | Male | `44100` / `PCM16` | `9.16s` | `41.3` | `0` | `122.48..368.87` | `n/a` | `n/a` | `83a4f1bf7f80…` |
| `clean_vocalset_female9_scales_straight_a` | `L3` | Female | `44100` / `PCM16` | `7.79s` | `39.5` | `0` | `261.34..1034.44` | `n/a` | `n/a` | `d82ce344ad26…` |

## Natural Weak-Fundamental Studio Instruments Confirmed Before SpectraCraft Execution

Even on pristine studio single-instrument notes (`0` clips, high SNR, `0` digital retuning), multiple real acoustic instruments naturally exhibit `H1 < 5%` of total harmonic power (`H1 << H2`):
- `clean_tinysol_violin_g3_mf`: `H1 power = 1.80%`, `H1 vs H2 = -13.42 dB`, dominant harmonic = `H5`
- `clean_tinysol_viola_c3_mf`: `H1 power = 0.09%`, `H1 vs H2 = -26.46 dB`, dominant harmonic = `H2`
- `clean_tinysol_cello_c2_mf`: `H1 power = 1.10%`, `H1 vs H2 = -7.59 dB`, dominant harmonic = `H3`
- `clean_tinysol_contrabass_e1_mf`: `H1 power = 0.28%`, `H1 vs H2 = -22.87 dB`, dominant harmonic = `H2`
- `clean_tinysol_oboe_a4_mf`: `H1 power = 2.76%`, `H1 vs H2 = -6.33 dB`, dominant harmonic = `H4`
- `clean_tinysol_bassoon_c2_mf`: `H1 power = 2.21%`, `H1 vs H2 = -0.86 dB`, dominant harmonic = `H8`
- `clean_tinysol_bassoon_e4_mf`: `H1 power = 1.54%`, `H1 vs H2 = -17.97 dB`, dominant harmonic = `H2`
- `clean_tinysol_horn_f2_mf`: `H1 power = 1.75%`, `H1 vs H2 = -6.65 dB`, dominant harmonic = `H4`
- `clean_tinysol_trombone_cs3_mf`: `H1 power = 2.93%`, `H1 vs H2 = -1.65 dB`, dominant harmonic = `H3`
- `clean_tinysol_tuba_fs1_pp`: `H1 power = 0.24%`, `H1 vs H2 = -20.70 dB`, dominant harmonic = `H3`
- `clean_tinysol_accordion_c3_mf`: `H1 power = 1.65%`, `H1 vs H2 = -5.29 dB`, dominant harmonic = `H3`
- `clean_qm_piano_c2_isolated`: `H1 power = 0.21%`, `H1 vs H2 = -23.27 dB`, dominant harmonic = `H2`
- `clean_guitarset_hex_g3_single`: `H1 power = 2.76%`, `H1 vs H2 = -13.37 dB`, dominant harmonic = `H2`
