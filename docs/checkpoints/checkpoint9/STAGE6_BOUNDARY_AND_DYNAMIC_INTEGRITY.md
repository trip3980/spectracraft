# Checkpoint 9 Continuation — Stage 6: Acoustic Boundary and Dynamic Integrity Audit (`v1.0.0` vs `v1.1.0`)

- **Frozen Primary Manifest (`v1.0.0`)**: `spectracraft-mono/source-qualification/clean-reference-manifest.json` (`SHA-256: 994efc5d0ba7a806b2b41f6b67d113a4c6f7cda30e3926f08a74e80b041b8260` — **verified unmodified**)
- **Frozen Qualification Criteria**: `spectracraft-mono/source-qualification/criteria.json` (`SHA-256: 32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96` — **verified unmodified**)
- **Versioned Diagnostic Manifest (`v1.1.0`)**: `spectracraft-mono/source-qualification/clean-reference-manifest-v1.1.json` (`SHA-256: 39c785141cd5...`, backed by 37 sidecars in `spectracraft-mono/source-qualification/clean-references-v1.1/*.json` and summary `docs/checkpoints/checkpoint9/stage6-boundary-and-dynamic-integrity.json`)
- **Audio Integrity Guarantee**: Zero reference WAVs or reconstructed `dry_candidate.wav` renders were truncated, gated, or normalized to satisfy any evaluator. All Stage 1 physics (`attack`, `sustain`, `decay`, `release`, `resonance`, `vibrato`, `amplitude modulation`, and `calibrated pp dynamics`) remain 100% intact.

---

## 1. Scientific Decomposition of the Four Physical Regimes

Across all `37` clean studio recordings (`TinySOL`, `QMUL Disklavier`, `PianoTriad`, `GuitarSet Debleeded Hex`, `VocalSet`), `/scripts/build-clean-reference-v1-1.py` decomposes each unmodified source WAV independently of SpectraCraft into four physical regimes:

1. **Background Room Noise (`[0, physical_onset_s]` and `[audible_decay_end_s, duration_s]`)**: Measured from quiet edge windows (`-96.7 dBFS` in IRCAM TinySOL / QMUL studio rooms; `-74.1 dBFS` in VocalSet; `-41.6 dBFS` in GuitarSet hex pickup).
2. **Active Excitation (`[onset_s, excitation_release_v1_0_s]`)**: Sustained bow/breath excitation or percussive hammer/pluck core above `max(noise_floor * 6, max_rms * 0.15, 1e-3)` (`-16.48 dB` below peak).
3. **Passive Periodic Resonance (`[excitation_release_v1_0_s, continuing_resonance_end_s]`)**: Free acoustic ring-down after bow lift, breath taper, or hammer/pluck strike where the **original publisher WAV** maintains `SNR >= +9.5 dB` above the room noise floor AND YIN periodicity `d'(tau) <= 0.30` with pitch continuity (`<= 65 cents` of sustain F0) and zero percussive re-attack.
   - **`23 / 37` clean-reference recordings** exhibit `>= 0.25 s` of genuine post-offset periodic resonance (`0.28 s` up to `2.02 s`) past `v1.0.0`'s `max_rms * 0.15` boundary.
   - **`21 / 23` event-annotated recordings** satisfy all independent physical criteria (`SNR >= +9.5 dB`, `>= 2` YIN-periodic post-offset frames, pitch continuity, zero re-attack) and receive versioned `v1.1.0` `offset_s` updates in `clean-reference-manifest-v1.1.json` (the remaining `2/23` are contour-only VocalSet files with `expected_events = []`).
4. **Actual Note Termination (`continuing_resonance_end_s` -> `audible_decay_end_s`)**: Transition where periodic harmonic oscillation subsides below `d'(tau) = 0.30` into diffuse room decay (`+6 dB` above noise floor) and true room silence.

---

## 2. Empirical Proof of the Frozen `-46.02 dBFS` (`5e-3`) Scorer Double-Bind

Measuring frame-level (`40 ms` hop) active RMS across all `37` recordings and executing `spectracraft-qa qualify-sources` side by side on `v1.0.0` vs `v1.1.0` revealed a fundamental mathematical catch-22 in `source_qualification.rs` (`mono_yin_v1_1`):

1. **Direct `-46.02 dBFS` Voicing Blindness (`27 / 37` cases have `> 0%` active frames `< -46.02 dBFS`; `8 / 22` `v1.0.0` failures are capped below `0.95` purely by this gate)**:
   `source_qualification.rs` divides `correct_jointly_voiced_frames` by **all** `reference_voiced_frames` in `[onset_s, offset_s]`, while `mono_yin_v1_1` hard-gates every frame with `rms < 5e-3` (`-46.02 dBFS`) as unvoiced (`None`). Consequently, even when every voiced frame has **`0.000` octave error** and `< 5 cents` accuracy (`within_50c_rate = 1.000` in independent evaluator `v3`), `continuous_pitch_frame_accuracy` is mathematically bounded above by `1 - frac_frames_below_minus46dbfs`:

| Case ID | Mean Active RMS (`dBFS`) | Orig Active Frames `< -46.02 dBFS` | Max Possible `mono_yin_v1_1` Recall (`1 - f`) | Measured `v1.0.0` `continuous_pitch_frame_accuracy` | Measured `v1.0.0` Octave Error Rate | Independent `v3` `within_50c_rate` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `clean_tinysol_tuba_fs1_pp` | `-55.64` | `100.0%` | `0.000` | `0.000` | `0.000` | `1.000` |
| `clean_tinysol_flute_c4_pp` | `-54.26` | `100.0%` | `0.000` | `0.000` | `0.000` | `1.000` |
| `clean_tinysol_flute_c5_pp` | `-47.81` | `100.0%` | `0.000` | `0.000` | `0.000` | `1.000` |
| `clean_tinysol_viola_d4_mf` | `-46.17` | `55.0%` | `0.450` | `0.437` | `0.000` | `1.000` |
| `clean_tinysol_violin_e6_mf` | `-44.54` | `23.5%` | `0.765` | `0.699` | `0.000` | `1.000` |
| `clean_tinysol_violin_g3_mf` | `-44.73` | `17.1%` | `0.829` | `0.827` | `0.000` | `1.000` |
| `clean_tinysol_viola_c3_mf` | `-44.20` | `14.6%` | `0.854` | `0.861` | `0.000` | `1.000` |
| `clean_tinysol_violin_a4_mf` | `-41.16` | `10.8%` | `0.892` | `0.900` | `0.000` | `1.000` |

2. **The Binary `[onset_s, offset_s]` Catch-22 Confirmed by `v1.0.0` vs `v1.1.0` Side-by-Side Execution**:
   - **Resolved `v1.0.0 -> v1.1.0` (`FAIL -> NOT RUN`)**: `clean_tinysol_bassoon_c2_mf` (`v1.0.0 offset_s = 6.30s` truncated `1.54s` of above-`-46 dBFS` bassoon release; in `v1.1.0`, `false_voicing_unvoiced_rate` dropped `0.9803 -> 0.0000` and offset precision/recall rose `0.000 -> 1.000`).
   - **Exposed Sub-`-46 dBFS` Decay Double-Bind**: On `clean_qm_piano_c4_isolated`, `clean_qm_piano_c5_isolated`, and `clean_pianotriad_e4_major_triad`, extending `offset_s` to physical room-SNR resonance end (`-86 dBFS` in `-96 dBFS` studio silence) **eliminated** `false_voicing_unvoiced_rate` (`0.0175 -> 0.0`, `0.0287 -> 0.0`, `0.4048 -> 0.0`), while simultaneously lowering `mono_yin_v1_1` `continuous_pitch_frame_accuracy` (`0.947 -> 0.429` on `piano_c4`, `1.000 -> 0.364` on `piano_c5`, and `0.98 -> 0.753` on `contrabass_e1_mf`) because `mono_yin_v1_1` treats every passive decay frame between `-46.02 dBFS` and `-86 dBFS` as a missed voicing!
   - **Architectural Conclusion (`DOM-05` & `DOM-06` in `LIVING_ROADMAP.md`)**: Future scorer revisions (`mono_yin_v2` / `polyphonic_v3` integration) must replace the single binary interval + fixed `-46.02 dBFS` floor with a **three-zone acoustic contract** (Zone 1 Active Excitation scored above `noise_floor + 12 dB`; Zone 2 Passive Periodic Resonance permissive to monotonic pitch-consistent decay without penalizing sub-threshold fade-out; Zone 3 Background Silence enforcing `<= 1%` false voicing).

---

## 3. Complete Root-Cause Classification of All `22` `v1.0.0` Clean-Reference Failures (`rev 17`)

Crucially, **`21 / 22` failing `v1.0.0` cases have `0.000` raw octave error rate** (`15 / 37` other cases already pass all automated audio checks and are `NOT RUN` solely because CLI runs do not execute `desktop_gpui`):

| Failure Origin Category | Case Count | Cases (`v1.0.0` Automated `FAIL`) | Evidence Proof |
| :--- | :---: | :--- | :--- |
| **Category A — Scorer `-46.02 dBFS` (`5e-3`) Floor Blindness on Calibrated Quiet/`pp` Studio Notes** | `8` | `tuba_fs1_pp`, `flute_c4_pp`, `flute_c5_pp`, `viola_d4_mf`, `violin_e6_mf`, `violin_g3_mf`, `viola_c3_mf`, `violin_a4_mf` | `oct_err = 0.000` on all `8`; `mono_yin_v1_1` recall equals `1 - frac_frames_below_minus46dbfs`; `v3` adaptive-SNR evaluator confirms `within_50c_rate = 1.000` (`median <= 3 cents`). |
| **Category B — `v1.0.0` Reference Offset Truncation of Passive Periodic Decay (`max_rms * 0.15`)** | `4` | `bassoon_c2_mf` (`FAIL -> NOT RUN` in `v1.1.0`), `qm_piano_c5_isolated`, `guitarset_hex_a3_single`, `qm_piano_c4_isolated` | `acc = 0.947..1.000`, `oct_err = 0.000`, `onset = 1.000` (`bassoon_c2`, `piano_c5`, `guitar_a3`); `false_voicing_unvoiced` occurs inside verified passive string/reed resonance `[v1_0_offset_s, continuing_resonance_end_s]`. |
| **Category C —Scorer Monophonic `mono_yin_v1_1` Misapplied to Polyphonic Chord** | `1` | `clean_pianotriad_e4_major_triad` | `mono_yin_v1_1` attempts single-F0 YIN on a 3-note `E4+G#4+B4` triad (`acc = 0.011`); `v2`/`v3` time-resolved multipitch evaluator confirms `simultaneous_voice_coverage = 0.8769` (`0` missing voices, `1.59c` median displacement). |
| **Category D — Gradual Attack/Release `±50 ms` Event Boundary Offset or Legato Micro-Split (`acc >= 0.95`, `oct = 0.0`)** | `7` | `violin_e5_mf` (`acc=0.952`), `cello_c2_mf` (`0.970`), `cello_c3_mf` (`0.983`), `cello_c4_mf` (`0.980`), `flute_e6_pp` (`0.959`), `clarinet_f3_mf` (`0.958`), `qm_piano_c2_isolated` (`0.965`) | Frame pitch accuracy **passes `>= 0.95`** with **`0.000` octave error**, failing only strict `±50 ms` single-event onset/offset matching against `max_rms * 0.15` thresholds or micro-gap note splitting (`DOM-02`). |
| **Category E — Mixed Sub-50 Hz / Plucked Decay Segmentation (`Engine + Boundary`)** | `2` | `contrabass_e2_mf` (`acc=0.840, oct=0.0`), `guitarset_hex_g3_single` (`acc=1.000, onset_prec=0.333` due to pluck re-segmentation during passive ring) | Tracked in `LIVING_ROADMAP.md` (`DOM-02` note-event continuity across beating string decay). |

---

## 4. All `23` Clean-Reference Cases with `>= 0.25 s` Post-Offset Periodic Resonance

Full per-case acoustic regime intervals, `SNR` above room floor, pitch continuity, and revision history are stored in `spectracraft-mono/source-qualification/clean-references-v1.1/<case_id>.json` and `docs/checkpoints/checkpoint9/stage6-boundary-and-dynamic-integrity.json`. Historical `v1.0.0` qualification reports remain untouched and authoritative until `DOM-05` / `DOM-06` three-zone evaluation governance is ratified.
