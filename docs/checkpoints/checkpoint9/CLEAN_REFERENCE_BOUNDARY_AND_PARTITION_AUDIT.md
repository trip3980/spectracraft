# Clean-Reference Acoustic Boundary Uncertainty & Provenance Partition Audit (`v1.1`)

- **Frozen `clean-reference-manifest.json` SHA-256**: `994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260` (`unmodified`)
- **Boundary Audit JSON**: `docs/checkpoints/checkpoint9/clean-reference-boundary-uncertainty-v1.1.json`
- **Partition Extension JSON**: `spectracraft-mono/source-qualification/clean-reference-partitions-v1.1.json`

## 1. Independent Acoustic Boundary & Scorer-Floor Attribution (`Priority 4.2 & Priority 9`)

1. **`max_rms * 0.15` (`-16.48 dB`) Reference Tail Truncation**: `scripts/characterize-clean-reference-corpus.py` sets `active_thresh = max(noise_floor * 6.0, max_rms * 0.15, 1e-3)`. On percussive/plucked decays and tapered reed/bowed releases whose natural resonance continues `-17 dB` to `-40 dB` below peak while remaining `> 10 dB` above room noise with YIN `d'(tau) <= 0.30`, `v1.0` `offset_s` ends early (`v1_0_boundary_truncation_ge_250ms_count = 23`). Scorer frames after `v1.0 offset_s` are therefore labeled "annotated unvoiced" even while the physical instrument is still audibly ringing; per Priority 9, SpectraCraft does **not** truncate legitimate physical decay to satisfy `v1.0` amplitude-threshold offsets.
2. **Frozen `mono_yin_v1_1` `-46.02 dBFS` (`5e-3`) RMS Gate on Calibrated `pp` Notes**: `source_qualification.rs` marks frames with `rms < 5e-3` (`-46.02 dBFS`) unvoiced. Calibrated studio `pp` recordings (`clean_tinysol_viola_d4_mf`, `clean_tinysol_flute_c4_pp`, `clean_tinysol_flute_c5_pp`, `clean_tinysol_tuba_fs1_pp`) have natural active RMS below `-46.02 dBFS`, causing `mono_yin_v1_1` to report `0` voiced candidate frames when Stage 1 preserves true `pp` dynamics without artificial normalization.
3. **Sub-Bin Parabolic Interpolation Sign**: `characterize-clean-reference-corpus.py` line 240 used `(a0 - a2) / denom` rather than `(a2 - a0) / denom`; `v1.1` records `unseeded_spectral_comb_hz` with the corrected sign alongside unrestricted YIN (`[26, 2400 Hz]`), bounded YIN, and nominal `A4=440 Hz` MIDI.

### Cases with Significant `v1.0` Reference Tail Truncation (`>= 0.25 s` Periodic Resonance Past `v1.0 offset_s`)

| Case ID | Partition (`v1.1`) | `v1.0 offset_s` | Continuing Periodic Resonance End (`s`) | Truncated Periodic Tail (`s`) | Post-Offset Orig Periodic Frames |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `clean_tinysol_violin_g3_mf` | `development` | `6.36` | `7.58` | `1.22` | `29/50` |
| `clean_tinysol_violin_a4_mf` | `development` | `6.38` | `6.82` | `0.44` | `9/36` |
| `clean_tinysol_violin_e5_mf` | `development` | `6.90` | `7.46` | `0.56` | `12/30` |
| `clean_tinysol_violin_e6_mf` | `development` | `6.68` | `6.98` | `0.30` | `6/23` |
| `clean_tinysol_viola_c3_mf` | `validation` | `6.60` | `7.46` | `0.86` | `20/34` |
| `clean_tinysol_viola_d4_mf` | `validation` | `6.82` | `7.74` | `0.92` | `21/64` |
| `clean_tinysol_cello_c2_mf` | `validation` | `6.12` | `7.70` | `1.58` | `38/55` |
| `clean_tinysol_cello_c3_mf` | `validation` | `6.42` | `7.90` | `1.48` | `35/60` |
| `clean_tinysol_cello_c4_mf` | `validation` | `7.08` | `8.26` | `1.18` | `28/44` |
| `clean_tinysol_contrabass_e1_mf` | `development` | `8.44` | `11.14` | `2.70` | `66/89` |
| `clean_tinysol_contrabass_e2_mf` | `development` | `5.02` | `6.38` | `1.36` | `32/47` |
| `clean_tinysol_oboe_a4_mf` | `validation` | `6.32` | `6.66` | `0.34` | `7/8` |
| `clean_tinysol_bassoon_c2_mf` | `development` | `4.16` | `5.70` | `1.54` | `37/38` |
| `clean_tinysol_altosax_f3_mf` | `validation` | `7.72` | `7.98` | `0.26` | `5/5` |
| `clean_tinysol_trumpet_g4_ff` | `validation` | `5.84` | `6.10` | `0.26` | `5/5` |
| `clean_tinysol_accordion_c3_mf` | `validation` | `3.80` | `5.14` | `1.34` | `16/51` |
| `clean_tinysol_accordion_a4_mf` | `validation` | `4.40` | `4.94` | `0.54` | `12/52` |
| `clean_qm_piano_c2_isolated` | `development` | `3.04` | `3.34` | `0.30` | `6/46` |
| `clean_qm_piano_c4_isolated` | `development` | `1.80` | `3.10` | `1.30` | `31/77` |
| `clean_qm_piano_c5_isolated` | `development` | `1.62` | `3.22` | `1.60` | `38/81` |
| `clean_pianotriad_e4_major_triad` | `development` | `2.64` | `3.93` | `1.29` | `31/31` |
| `clean_guitarset_hex_g3_single` | `development` | `0.42` | `0.70` | `0.28` | `5/21` |
| `clean_guitarset_hex_a3_single` | `development` | `0.68` | `1.38` | `0.70` | `16/17` |

## 2. Provenance-Grouped Clean-Corpus Partitions (`Priority 10`)

- **`development` (`23` v1.0 cases across `10` instrument/performer groups)**: `GuitarSet::Player_00`, `PianoTriad::piano_4`, `QMUL_Disklavier::Grand_Piano`, `TinySOL::Bass_Tuba`, `TinySOL::Bassoon`, `TinySOL::Clarinet_Bb`, `TinySOL::Contrabass`, `TinySOL::Flute`, `TinySOL::Horn`, `TinySOL::Violin`
- **`validation` (`14` v1.0 cases across `9` instrument/performer groups)**: `TinySOL::Accordion`, `TinySOL::Oboe`, `TinySOL::Sax_Alto`, `TinySOL::Trombone`, `TinySOL::Trumpet_C`, `TinySOL::Viola`, `TinySOL::Violoncello`, `VocalSet::female9`, `VocalSet::male4`
- **`untouched_holdout` (`6` newly extracted `CC BY 4.0` cases across `3` completely uninspected instrument/performer groups)**: `GuitarSet::Player_01`, `VocalSet::female2`, `VocalSet::male2`
- **Cross-partition `(dataset, instrument, performer)` overlap**: `0`.
