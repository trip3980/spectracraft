# Checkpoint 9 — Stage 9.4 & Stage 9.5: 16-Stage Pipeline Revalidation & Cross-Family Generalization

## 1. Revalidation of All 16 Pipeline Responsibilities (`Priority 0.18`)

Every upstream and downstream stage in `spectracraft-mono` was re-evaluated after the Stage 9.2 acoustic hypothesis correction (`reperform.rs`) to verify that earlier assumptions, workarounds, and family dispatch boundaries hold cleanly without masking or regression:

| # | Pipeline Responsibility | Code Surface | Revalidation Result |
|---:|---|---|---|
| 1 | Multichannel import & explicit mono fold-down inspection | `reperform::inspect_imported_audio`, `app_session.rs` | `PASS` — Preserves per-channel layout metadata, phase correlation, and mono-downmix attenuation warnings without silent channel dropping. |
| 2 | Sample-rate decimation & capability-specific HPF (`min_f0 * 0.72`) | `reperform.rs` (`analyze_harmonic_source`) | `PASS` — `12 kHz` decimation + capability-adaptive HPF preserves `41.2 Hz` contrabass `E1` and `46.25 Hz` tuba `F#1` while rejecting DC/sub-rumble. |
| 3 | Window length, zero-padded FFT resolution (`df`), and `5 ms` hop (`HOP_S`) | `reperform.rs` | `PASS` — `win > 600` (`nfft = 8192`, `df = 1.46 Hz`) resolves sub-`65 Hz` fundamentals; boundary recovery recovers truncated attack/release skirts within `half_win_frames`. |
| 4 | Local noise-floor annulus & spectral peak prominence | `local_floor_at_scratch`, `local_harm_amp_prom` | `PASS` — Low-register (`<= 115 Hz`) YIN odd-period check (`yin_proves_odd_period`) prevents narrow harmonic bin spacing from penalizing `46 Hz` low brass when `H1` falls inside the annulus skirt. |
| 5 | Candidate F0 generation (FFT peaks + integer subharmonics + NSDF/YIN lag) | `reperform.rs` (`cands`) | `PASS` — Generates subharmonic candidates down to `cfg.min_f0`, capturing completely missing-`H1` fundamentals (`196 Hz` `H2..H5` test `PASS`). |
| 6 | Harmonic comb salience & stiff-string inharmonicity (`f_h = h*f0*sqrt(1+B*h^2)`) | `reperform.rs` (`harm_pw`, `odd_sal`, `even_sal`) | `PASS` — Klapuri `amp^0.60` compressed salience + quadratic upper-partial tolerance (`tol_hi`) prevents single loud upper formants (`H2`/`H3`) or stretched piano partials from defeating true `f0`. |
| 7 | Time-domain YIN CMNDF `d'(τ)` & McLeod NSDF agreement | `reperform.rs` (`yin_d_at`, `nsdf_at`, `PitchHypothesis.yin_confidence`) | `PASS` — Exact parabolic-interpolated YIN CMNDF `d'(τ)` combined with NSDF (`period_quality`) disambiguates `T0` vs `T0/2` without octave folding. |
| 8 | Virtual-subharmonic vs true missing-`H1` disambiguation | `reperform.rs` (`low2_pw`, `low3_pw`, `sub_octave_plausible`, `sub_guard`) | `PASS` — Rejects `>= 1/3` and `>= 1/4` virtual subharmonics (`82.4 Hz` on `4:5:6` piano triad, `282 Hz` on `3:4` violin double-stop) while preserving weak-`H1` bassoon `E4` (`329.3 Hz`) and missing-`H1` `196 Hz`. |
| 9 | Studio noise-floor estimation & quiet `pp` gating | `reperform.rs` (`edge_floor_est`, `silence_floor`, `coherent_quiet_period`) | `PASS` — 1st-percentile floor (`sorted_levels[len / 100]`) preserves pre-trimmed sustained studio notes and `-55 dBFS` `pp` tuba/flute while keeping `-78 dBFS` room noise at `0` notes. |
| 10 | Temporal continuity, competing-hypothesis hysteresis & coherent tonal gap bridging | `reperform.rs` (`selected`, `gap_len <= 6`) | `PASS` — Eliminates `violin_e6_mf` bow-change fragmentation (`10 -> 2` notes) and stabilizes polyphonic Voice 0 continuity without smearing genuine silences. |
| 11 | Step-pitch note segmentation & active re-attack (`Strike`) vs passive decay | `reperform.rs` (`cuts`, `repicks`, `sec_cuts`) | `PASS` — Segments sequential octave leaps (`A3 -> A4`), legato fifths (`D4 -> A4`), and secondary polyphonic voice pitch steps (`sec_cuts`), while distinguishing passive decay (`0` re-picks) from `+9 dB` re-plucks. |
| 12 | Post-offset sympathetic resonance tail vs active sustain | `reperform.rs` (`ext_ratios`) | `PASS` — Bounded harmonic-prominence decay extension (`!unison`) preserves natural string/piano release without spawning false active excitations. |
| 13 | Multi-voice harmonic ownership (`max_poly_voices = 1..3`) | `reperform.rs` (`claimed_voices`, `k = 1..=16`) | `PASS` — Eliminates `H2`/`H3`/`H10` phantom voices on `C2` piano (`[65.3, 130.5, 196.1] -> [65.3]`) while retaining `3/3` voices on `E4+G#4+B4` piano triad and `2/2` voices on `violin_track190`. |
| 14 | Expressive `A0` contour preservation vs `A1` opt-in pitch placement | `reperform.rs` (`PitchPlacementMode::Off` default) | `PASS` — `A0` preserves `±35c` (`70c` p2p) vibrato and continuous `+200c` pitch bends unquantized; `A1` remains strictly opt-in (`--pitch-placement on`). |
| 15 | Source-free physical modal/waveguide/formant synthesis (`Stage 1`..`Stage 5`) | `reperform.rs`, `voice_model.rs`, `room_ir.rs`, `plugin_slot.rs` | `PASS` — Zero original PCM, source phase, or residual copying (`dry_sha256 != orig_sha256` on `37/37` clean fixtures); pipeline order `Stage 1 -> 2 -> 3 -> 4 -> 5` untouched. |
| 16 | Independent qualification & rendered-WAV scoring (`mono_yin_v1_1` + multi-pitch + `verify-rendered-frequencies.py`) | `source_qualification.rs`, `scripts/verify-rendered-frequencies.py` | `PASS` — `criteria.json` (`32e0ac43...`) untouched; documented monophonic YIN limitation on `3:4` polyphonic double-stops (`GCD = 212.6 Hz`) alongside polyphonic recall `1.000`. |

---

## 2. Stage 9.4 Generalized 15-Case Acoustic Stress Suite (`Priority 6.5`)

`spectracraft-mono/tests/acoustic_fundamental_regressions.rs` verifies all 15 generalized clean-signal acoustic regimes under `A0` (`PitchPlacementMode::Off`, `StraightenMode::Off`, `note_consistency: false`, zero manual instructions):

1. `stage9_1_weak_h1_strong_h2_reed_single_note_identifies_true_fundamental` (`330 Hz` bassoon weak `H1`)
2. `stage9_1_low_struck_piano_single_note_does_not_spawn_harmonic_partial_voices` (`65.41 Hz` `C2` stiff-string piano)
3. `stage9_1_major_triad_4_5_6_does_not_hallucinate_virtual_subharmonic_bass` (`E4+G#4+B4` `4:5:6` triad)
4. `stage9_1_quiet_pp_low_brass_note_detected_while_room_floor_stays_unvoiced` (`46.25 Hz` `-55.6 dBFS` tuba vs `-78 dBFS` noise)
5. `stage9_1_bowed_perfect_fourth_double_stop_retains_both_fundamentals_without_octave_jump` (`638.6 + 851.5 Hz` `3:4` violin dyad)
6. `stage9_4_isolated_fundamental_sine_identifies_exact_f0` (`440 Hz` pure sine)
7. `stage9_4_natural_harmonic_series_single_note_and_dry_render` (`220 Hz` `1/h` harmonic series)
8. `stage9_4_completely_missing_h1_consecutive_harmonics_recovers_true_f0` (`196 Hz` `H1 = 0`, `H2..H5`)
9. `stage9_4_dominant_third_harmonic_formant_keeps_true_fundamental` (`261.63 Hz` dominant `H3`)
10. `stage9_4_odd_harmonic_cylindrical_reed_identifies_chalumeau_f0` (`174.61 Hz` `H1+H3+H5+H7` clarinet)
11. `stage9_4_genuine_sequential_octave_leap_preserves_upper_octave_note` (`220 Hz -> 440 Hz` sequential octave)
12. `stage9_4_legato_overlapping_harmonic_family_transition_segments_cleanly` (`293.66 Hz -> 440 Hz` `2:3` legato fifth)
13. `stage9_4_expressive_vibrato_preserved_without_flattening_in_a0` (`440 Hz`, `5.8 Hz`, `±35c` vibrato)
14. `stage9_4_continuous_pitch_bend_glide_preserved_in_a0` (`329.63 Hz -> 369.99 Hz` `+200c` continuous bend)
15. `stage9_4_passive_resonance_decay_vs_active_repluck_distinguished` (`196 Hz` passive decay vs `+9 dB` re-pluck)

---

## 3. Stage 9.5 Cross-Family Generalization & VocalSet Non-Regression

- **Human Singing (`voice_model.rs`)**: Zero code modifications to `voice_model.rs`; all 3 VocalSet clean fixtures (`female9_long_straight_a`, `male4_long_pp_a`, `female9_scales_straight_a`) produce identical cues and `0.00 cents` rendered-frequency delta (`+1.47c`, `+0.51c`, `+0.51c`).
- **Woodwinds (`flute`, `clarinet`, `oboe`, `bassoon`, `alto sax`)**: `bassoon_e4_mf` (`+1199.3c -> -4.4c`) and `altosax_f3_mf` (`FAIL -> PASS`) fixed; `flute` (`c4_pp`, `c5_pp`, `e6_pp`), `clarinet` (`f3_mf`, `a5_mf`), `oboe` (`a4_mf`), and `bassoon_c2_mf` all remain within `[-1.5c, +15.5c]` with `0.0%` octave error and `100%` coverage.
- **Brass (`trumpet`, `horn`, `trombone`, `tuba`)**: `tuba_fs1_pp` recovered (`0.0% -> 88.9%` coverage, `+13.9c`, `0.0%` octave error); all `mf`/`ff` brass fixtures remain `PASS` (`0.0%` octave error, `100%` coverage).
- **Bowed & Plucked Strings (`violin`, `viola`, `cello`, `contrabass`, `guitar`)**: `contrabass_e1_mf` (`4.9% -> 0.0%` octave error, `FAIL -> PASS`) and `violin_e6_mf` (`1.6% -> 0.0%` octave error, `96.9% -> 100%` coverage) improved; `guitarset_hex_g3` and `a3` unchanged (`0.0%` octave error, `100%` coverage).
- **Keyboards & Free Reed (`grand piano`, `accordion`)**: `piano_c2` (`+1223.8c -> +25.1c`, `52.6% -> 0.0%` octave error), `pianotriad_e4_major_triad` (`3/3` voices recalled within `2.4c`), and `accordion` (`c3_mf`, `a4_mf` `PASS`, `~1.2c`).
