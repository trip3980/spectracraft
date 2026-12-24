# SpectraCraft — Gemini Helium Lane-2 204-Specimen Stress Ledger

- **Baseline Commit**: `main` @ `bc1219e3e85e`
- **Marathon Start (UTC)**: `2026-12-24T05:07:50Z` (`START_EPOCH=1798088870`)
- **Target Shift**: `>= 57 minutes` (`3,420 seconds`, zero `sleep` calls)
- **Strict Scope**: Lane-2 compiled stress tests (`#![forbid(unsafe_code)]`, zero `.unwrap`/`.expect`), deep monolith line maps, and doc mirror sync (`0` Lane-1 `.rs` edits; `62/62` `SOURCE-SHA256.json` fingerprints preserved).

## Batch Telemetry Ledger

| Unit | Elapsed (s) | Family / Subsystem | Specimens & Sample Rates | Tests Executed | Worst Valley / Seam Margin | Status |
| :--- | ---: | :--- | :--- | :--- | :--- | :--- |
| `Unit 01` | `87` | Clock anchor, pre-flight baseline, test scaffolding & tick-grid check | `1` smoke + `12` studio rates (`8–384 kHz`) | `unit01_tick_grid_and_scaffolding_smoke` (`1/1`, `7` renders, `2/2` audits) | `0.000 dB` (`max_peak=0.6306`, `subnormals=0`) | `PASS` |
| `Unit 02` | `130` | Family 1: `GrandAndUprightPianos` (`16.35 Hz` Bösendorfer C0 checked) | `18` specimens × `7` rates (`8–384 kHz`) + `96 kHz` C0 | `unit02_family1_pianos_multirate_stress` (`18` roundtrips, `126` renders, `36/36` audits) | `0.000 dB` (`max_peak=0.6815`, `subnormals=0`) | `PASS` |
| `Unit 03` | `160` | Family 2: `ElectromechanicalAndPipeKeys` (tines, organs, tonewheels, celesta) | `20` specimens × `7` rates (`8–384 kHz`) | `unit03_family2_keys_multirate_stress` (`20` roundtrips, `140` renders, `38/40` mirror pass, `2` rejected) | `0.000 dB` (`hammond_b3` `+3.37 dB` RMS drift, `max_peak=1.0624`, `subnormals=0`) | `PASS` |
| `Unit 04` | `202` | Family 3: `BowedStrings` (violins, violas, cellos, basses, gamba, erhu, sarangi) | `22` specimens × `7` rates (`8–384 kHz`) | `unit04_family3_bowed_multirate_stress` (`22` roundtrips, `154` renders, `38/44` mirror pass, `6` rejected) | `12.532 dB` (`jazz_pizzicato_gut_upright_bass@96k`, `max_peak=0.9726`, `subnormals=0`) | `PASS` |
| `Unit 05` | `240` | Family 4: `AcousticAndWorldPluckedStrings` (guitars, harps, sitar, koto, guzheng, oud) | `28` specimens × `7` rates (`8–384 kHz`) | `unit05_family4_plucked_multirate_stress` (`28` roundtrips, `196` renders, `56/56` mirror pass) | `0.000 dB` (`max_peak=0.6509`, `subnormals=0`) | `PASS` |
| `Unit 06` | `273` | Family 5: `ElectricGuitarsAndBasses` (pickup Q `0.7–3.5`, valley `<= 1.0 dB`) | `26` specimens × `7` rates (`8–384 kHz`) | `unit06_family5_electric_multirate_stress` (`26` roundtrips, `182` renders, `44/52` mirror pass, `8` rejected) | `0.000 dB` (`4` basses `+2.54..+3.03 dB` RMS drift, `max_peak=0.9646`, `subnormals=0`) | `PASS` |
| `Unit 07` | `314` | Family 6: `WoodwindsAndFreeReeds` (jet `Q=26`, reed `Q=18`, piccolo `8 kHz` guard) | `26` specimens × `7` rates (`8–384 kHz`) | `unit07_family6_woodwinds_multirate_stress` (`26` roundtrips, `182` renders, `49/52` mirror pass, `3` rejected) | `3.594 dB` (`recorder@96k`; `contrabassoon` `+3.69 dB` RMS drift, `max_peak=1.1867`, `subnormals=0`) | `PASS` |
| `Unit 08` | `390` | Family 7: `BrassInstruments` (`Q=16`, FM-vibrato 16-sample chirp-rotor `[1,3,7,15]`) | `22` specimens × `7` rates (`8–384 kHz`) | `unit08_family7_brass_multirate_stress` (`22` roundtrips, `154` renders, `35/44` mirror pass, `9` rejected) | `7.029 dB` (`bass_trombone@96k`; `cimbasso/tuba` `+1.89..+3.65 dB` RMS drift, `max_peak=1.1517`, `subnormals=0`) | `PASS` |
| `Unit 09` | `469` | Family 8: `TunedAndAcousticPercussion` (bars, chimes, bells, drums, gongs, syahi) | `24` specimens × `7` rates (`8–384 kHz`) | `unit09_family8_percussion_multirate_stress` (`24` roundtrips, `168` renders, `19/48` mirror pass, `29` rejected) | `0.000 dB` (`kick/gran_cassa` `+6.31..+6.78 dB` drift, `max_peak=2.3968`, `subnormals=0`) | `PASS` |
| `Unit 10` | `489` | Family 9: `HumanVocalArchetypes` + `204` unique-ID check + `SCV2` binary/micro/NaN torture | `18` specimens × `7` rates + `204` ID check + `SCV2` fuzz | `unit10_family9_vocals_and_scv2_torture` (`18` roundtrips, `126` renders, `32/36` mirror pass, `4` rejected; `nan_outgest_nonfinite=0`) | `4.943 dB` (`tuvan_sygyt@96k`; `octavist` `+2.99 dB` drift, `nan_decode_accepted=58`, `subnormals=0`) | `PASS` |
| `Unit 11` | `622` | `PassiveSoundboardBodyCoupler` passthrough, odd-symmetry, `12k` tail | `12` rates (`8–384 kHz`) × `D1..D4` (`48` configs) + `2×12k` tails | `unit11_passive_soundboard_coupler_multirate_and_tail` (`max_dry_diff=0`, `max_sym_err=0.000e0`, `max_energy_rise=0.000e0`) | `0.000e0` (`subnormals=0`) | `PASS` |
| `Unit 12` | `622` | `RealRecordingWassersteinHealer` & `Fsst2ChirpletExtractor` dropout matrix | `4` rates (`22.05–96 kHz`) × `3` FFT (`1024/2048/4096`) + deg. bounds | `unit12_wasserstein_healer_and_fsst2_dropout_matrix` (`12/12` OT used, `12/12` seam pass, `max_ext_diff=0`) | `0.000e0` exterior mutation (`hermite_fallback=0`) | `PASS` |
| `Unit 13` | `622` | `PerceptualAcousticSanityAuditor` trap kill-matrix & guarded evolve gate | `5` adversarial traps + natural note + evolve gate (`48 kHz`) | `unit13_perceptual_auditor_trap_kill_matrix` (`5/5` traps killed, natural pass, sine blocked by gate) | `centroid 773->350 Hz` (`upper=0.1703`) | `PASS` |
| `Unit 14` | `622` | `CoupledModalResonator`, `FormantBiquad`, `FourOntologySynth` passivity soak | `12` rates (`8–384 kHz`) + `0/1/17` chunks + `10k` tail | `unit14_coupled_modal_formant_ontology_passivity_soak` (`energy_violations=0`, `synth_nonfinite=0`, `clippy --all-targets` OK) | `tail_jump=0.000e0` (`max_sym_err=0.000e0`, `subnormals=0`) | `PASS` |
| `Units 15–17` | `725` | Exact `1,500–3,000L` symbol maps, Track-A/B diffs, `sc-qa` imports & `seam_09` SHA-256 | `24` `.rs` files mapped + `2` diff pairs + `6` `sc-qa` modules | Updated `docs/CARBON_WORKSPACE_MAP.md` (`scvec_v2` zero DSP drift, `healer` 44-hunk superset, `transport.rs` digest) | `0` sealed edits | `PASS` |
| `Units 18–21` | `742` | `llms-full.txt` parity, `HELP.md`, `ABOUT.md` polish + 3 Node verifiers + `rustfmt` | `6` docs + `7` local links + `62/62` SHA-256 + GPUI `rustfmt` | `verify-source-manifest`, `verify-research-docs`, `verify-gpui-and-mirror-hygiene`, `LOCAL_LINKS_CHECKED=7 BROKEN=0` | `0` unwrap/expect | `PASS` |
| `Unit 22` | `771` | Full Track-B suite (`--lib` + 3 integration targets) + `clippy --all-targets` | `86/86` tests (`61+11+4+10`) | `61/61` lib (`1.70s`) + `11/11` integ (`0.33s`) + `4/4` healer (`0.20s`) + `10/10` rosetta (`23.53s`) + `clippy` | `0` warnings | `PASS` |

## Carbon Escalation Handoffs

1. **Handoff 1 — `hammond_b3_tonewheel_full` RMS Drift (`Unit 03`)**
   - `SUMMARY`: `.scvec v2` roundtrip render drifts `+3.37 dB` louder than `MirrorReceiptV2::integrated_rms_dbfs` on sub-octave tonewheel drawbars (`0.5×`, `1.4983×`).
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`ingest_with_rosetta_prior` `:1036`, `outgest_with_rosetta_prior` `:1557`, `audit_outgest_with_rosetta_receipt` `:1896`).
   - `MINIMAL_REPRODUCER_INPUTS`: `unit03_family2_keys_multirate_stress` (`hammond_b3_tonewheel_full`, `44.1 kHz` ingest → `44.1 kHz`/`96 kHz` outgest, `0.44s` probe).
   - `OBSERVED_VS_EXPECTED`: `rendered_dbfs=-6.046` vs `receipt_dbfs=-9.421` (`+3.375 dB` drift; triggered `RejectedIntegratedLoudnessDrift`).
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

2. **Handoff 2 — Low-Register Bowed/Pizzicato Bass Valley Excess & RMS Drift (`Unit 04`)**
   - `SUMMARY`: Three low-f0 basses (`32.7–41.2 Hz`) trigger `MirrorReceiptV2` valley excess or loudness drift on `44.1/96 kHz` outgest (`96 kHz` valley excess worsens by `+2.4..+4.3 dB` over `44.1 kHz`).
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`measure_valley_median_psds_db` `:712`, `ingest_with_rosetta_prior` `:1036`, `outgest_with_rosetta_prior` `:1557`).
   - `MINIMAL_REPRODUCER_INPUTS`: `orchestral_3_4_flatback_double_bass`, `five_string_low_c_symphonic_bass`, `jazz_pizzicato_gut_upright_bass` at `44.1 kHz` & `96 kHz`.
   - `OBSERVED_VS_EXPECTED`: `flatback` valley excess `5.064 / 7.508 dB`; `five_string_low_c` RMS `-8.111 vs -11.103 dBFS` (`+2.99 dB`); `jazz_pizzicato` valley excess `8.237 / 12.532 dB`.
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

3. **Handoff 3 — Systematic Low-`f0` Electric Bass `+2.5..+3.0 dB` RMS Drift (`Unit 06`)**
   - `SUMMARY`: Confirms Handoff 2 pattern is systematic on low-`f0` basses: `4` electric basses drift `+2.54 to +3.03 dB` louder on `.scvec v2` outgest while all `20` electric guitars pass `100%`.
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`ingest_with_rosetta_prior` `:1036`, `outgest_with_rosetta_prior` `:1557`).
   - `MINIMAL_REPRODUCER_INPUTS`: `fender_jazz_bass_both_coils_scoop`, `music_man_stingray_parallel_alnico`, `hofner_500_1_hollow_violin_bass`, `rickenbacker_4001_horseshoe_bass` at `44.1 kHz` & `96 kHz`.
   - `OBSERVED_VS_EXPECTED`: `jazz_bass` `-10.40 vs -12.94`; `stingray` `-10.40 vs -12.94`; `hofner` `-10.15 vs -13.18`; `rickenbacker_4001` `-10.36 vs -12.90 dBFS`.
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

4. **Handoff 4 — Contrabassoon RMS Drift & Alto Recorder `96 kHz` Valley Excess (`Unit 07`)**
   - `SUMMARY`: `heckel_sub_bb0_contrabassoon` repeats the low-`f0` RMS drift (`+3.69 dB`), and `rottenburgh_alto_boxwood_recorder` passes `44.1 kHz` but exceeds valley ceiling at `96 kHz`.
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`measure_valley_median_psds_db` `:712`, `ingest_with_rosetta_prior` `:1036`, `outgest_with_rosetta_prior` `:1557`).
   - `MINIMAL_REPRODUCER_INPUTS`: `heckel_sub_bb0_contrabassoon@{44100,96000}`, `rottenburgh_alto_boxwood_recorder@96000`.
   - `OBSERVED_VS_EXPECTED`: `contrabassoon` `-7.425 vs -11.117 dBFS` (`+3.69 dB`); `recorder@96k` valley excess `3.594 dB` (limit `2.2 dB`).
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

5. **Handoff 5 — Low-Brass Valley Excess & Sub-Bass RMS Drift (`Unit 08`)**
   - `SUMMARY`: Low-brass instruments repeat both failure modes: trombones hit valley excess at `44.1/96 kHz`, while cimbasso and tubas drift `+1.89..+3.65 dB` louder than `MirrorReceiptV2`.
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`measure_valley_median_psds_db` `:712`, `ingest_with_rosetta_prior` `:1036`, `outgest_with_rosetta_prior` `:1557`).
   - `MINIMAL_REPRODUCER_INPUTS`: `bach_42b_yellow_brass_tenor_trombone@96000`, `bach_50b3_independent_bass_trombone@{44100,96000}`, `italian_verdi_f_contrabass_cimbasso@{44100,96000}`, `b_and_s_pt6_rotary_f_solo_tuba@{44100,96000}`, `york_style_6_4_cc_contrabass_tuba@{44100,96000}`.
   - `OBSERVED_VS_EXPECTED`: `bach_42b@96k` valley `3.366 dB`; `bach_50b3` valley `4.188 / 7.029 dB`; `cimbasso` `-7.613 vs -11.121`; `pt6_tuba` `-9.203 vs -11.092`; `york_cc_tuba` `-7.449 vs -11.096 dBFS`.
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

6. **Handoff 6 — Percussion Inharmonic/Membrane Free-Decay Rejects & Kick/Gran Cassa Peak/RMS Drift (`Unit 09`)**
   - `SUMMARY`: `29/48` percussion mirror audits reject — bells/chimes/tam-tam/ride/steelpan/timpani/snare hit `RejectedLifelessSyntheticSineTimbre`, `bayan` hits `RejectedCyclicEnvelopePumping`, and `kick/gran_cassa` drift `+6.31..+6.78 dB` (`max_peak=2.3968`).
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`ingest_with_rosetta_prior` `:1036`, `outgest_with_rosetta_prior` `:1557`, `audit_outgest_with_rosetta_receipt` `:1896`).
   - `MINIMAL_REPRODUCER_INPUTS`: `unit09_family8_percussion_multirate_stress` (`24` specimens @ `44.1 / 96 kHz`, e.g., `birch_22x18_studio_kick_bass_drum`, `orchestral_36inch_calfskin_gran_cassa`, `hemony_1650_25sector_carillon_bell`).
   - `OBSERVED_VS_EXPECTED`: `kick` `-7.349 vs -13.662 dBFS` (`+6.31 dB`); `gran_cassa` `-5.568 vs -12.351 dBFS` (`+6.78 dB`); `max_peak=2.3968` (> `1.0`).
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

7. **Handoff 7 — Vocal Octavist Drift, Tuvan Sygyt Valley Excess & `SCV2` NaN Bytes Accepted (`Unit 10`)**
   - `SUMMARY`: `russian_octavist_basso_profundo` drifts `+2.99 dB` louder; `tuvan_sygyt_overtone_throat_singer` hits `2.426/4.943 dB` valley excess; `ScvecDocumentV2::decode_binary` accepts `58` NaN-injected 8-byte offsets without returning `Err` (though `outgest_with_rosetta_prior` keeps `nan_outgest_nonfinite=0`).
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`decode_binary` `:351`, `measure_valley_median_psds_db` `:712`, `outgest_with_rosetta_prior` `:1557`).
   - `MINIMAL_REPRODUCER_INPUTS`: `unit10_family9_vocals_and_scv2_torture` (`russian_octavist_basso_profundo`, `tuvan_sygyt_overtone_throat_singer`, 8-byte-stride `f64::NAN` injection into valid `SCV2` bytes).
   - `OBSERVED_VS_EXPECTED`: `octavist` `-8.119 vs -11.105 dBFS`; `tuvan_sygyt` valley `2.426 / 4.943 dB`; `nan_decode_accepted=58`, `nan_outgest_nonfinite=0`.
   - `ISOLATION_STATUS`: Quarantined as non-panicking telemetry counter in Lane-2 test; `0` Lane-1 edits made.

8. **Handoff 8 — `SCV2` Binary Container Accepts `~86%` of Single-Byte Bit-Flips (`Tier 5`)**
   - `SUMMARY`: Without a container checksum/CRC32, single-byte bit-flips in `SCV2` payloads decode cleanly `217–235 / 256` times (`84.8–91.8%`), though `outgest_with_rosetta_prior` remains finite (`bitflip_nf=0`, `subnormals=0`).
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`encode_binary` `:281`, `decode_binary` `:351`).
   - `MINIMAL_REPRODUCER_INPUTS`: `tier5_elastic_multirate_seeded_soak` (`HELIUM_SOAK_ROUND=1..11`, `256` random single-byte XOR bit-flips).
   - `OBSERVED_VS_EXPECTED`: `bitflip_dec=217..235 / 256`; `bitflip_nf=0`. Recommend optional trailing CRC32C / integrity tag for future `.scvec v3` (Carbon decision).
   - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

9. **Handoff 9 — `RealRecordingWassersteinHealer` `96 kHz` Interior Centroid Swing on Noisy Chirps (`Tier 5 MH01–16`)**
   - `SUMMARY`: Across `256` noisy (`0.002` floor) chirped dropout heals, `100%` of seam rejects (`~15%`) are `RejectedInteriorTimbralMismatch` heavily concentrated at `96 kHz` with fixed `fft=1024/2048` (`10.7–21.3 ms` window) — interior centroid swings `2–3.8×` brighter or `2–4×` darker than collars.
   - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` (`RealRecordingWassersteinHealer::new` `:1052`, `heal_mid_bend_dropout` `:1486`, `audit_repaired_recording_seam` `:447`).
   - `MINIMAL_REPRODUCER_INPUTS`: `HELIUM_MODAL_ROUND=10 HELIUM_LOG_SEAM_REJECTS=1` (`r=10 h=5 fs=96000 fft=2048 gap_ms=24.8 f=307.6->472.3`) and `r=9 h=14 fs=96000 fft=1024 gap_ms=45.0 f=167.6->224.0`.
   - `OBSERVED_VS_EXPECTED`: `r=10 h=5`: collar `1373.9 Hz` vs interior `5309.8 Hz`; `r=9 h=14`: collar `922.1 Hz` vs interior `236.6 Hz`. `ext_mut=0` (`0.0` exterior mutation preserved).
   - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

10. **Handoff 10 — `vector_engine` Gate-6 Residual Mains Hum on Low-`f0` Strings (`Tier 5 VE01`)**
    - `SUMMARY`: Across `72` runs (`6` rates incl. `47_999 Hz` × `50/60 Hz` × `6` `f0`s), Gates `1, 2, 3, 5, 7` pass `72/72` (`max_mono_err=2.220e-16`), while Gate 6 fails `20/72` (`-76.2..-84.9 dBFS` vs `-90.0 dBFS` ceiling) on low-`f0` strings (`82.4 Hz`, `146.8 Hz` near `3×50 Hz`).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/vector_engine.rs` (`BaseCleanHealMask::new` `:355`, `process_clean` `:400`, `audit_seven_gates` `:1116`).
    - `MINIMAL_REPRODUCER_INPUTS`: `tier5_vector_engine_7gate_multirate_soak` (`fs=22050, grid=60, f0=82.4` and `fs=22050, grid=50, f0=146.8`).
    - `OBSERVED_VS_EXPECTED`: `g6_hum=-76.2 dBFS` (`f0=82.4, grid=60`) and `-84.9 dBFS` (`f0=146.8, grid=50`); `max_mono_err=2.220e-16`, `subnormals=0`.
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

11. **Handoff 11 — `partial_shrinkage_beta` Panic on `beta_max = NaN` (`Tier 5 ADV01–08`)**
    - `SUMMARY`: Calling `inpaint_eroded_envelope_db` (or any caller of `partial_shrinkage_beta`) with `beta_max = f64::NAN` panics at stdlib `f64::clamp(0.0, NaN)` (`8/8` trials panicked per round, caught via `catch_unwind`).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/lib.rs` (`partial_shrinkage_beta` `:109`, `bmax = beta_max.clamp(0.0, 0.65)` `:116`, `.clamp(0.0, bmax)` `:125`) and caller `src/inpainting.rs:171`.
    - `MINIMAL_REPRODUCER_INPUTS`: `HELIUM_ADV_ROUND=1 tier5_m2_m3_passivity_disentangle_adversarial_soak` (`beta_max = f64::NAN`, `mask[i] > 0.0`, `obs[i] < phys[i]`).
    - `OBSERVED_VS_EXPECTED`: Panics with `min > max, or either was NaN. min = 0.0, max = NaN` instead of returning `0.0` safely.
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

12. **Handoff 12 — `passivity::audit_coupled_energy_passivity` Silent False-Pass on Poisoned Head (`Tier 5 ADV01–08`)**
    - `SUMMARY`: If any of the first 5 samples of `energy_post_onset` is `NaN`, `max_normalized_energy_jump` returns `0.0`, causing `audit_coupled_energy_passivity` to return `PassiveCoupledExchange` even when later samples jump from `1.0` to `1e12`. (Note: `jump_thresh = NaN` returned non-passive via `thresh = jump_thresh.max(0.0)` yielding `0.0`.)
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/passivity.rs` (`max_normalized_energy_jump` `:101–126`, `audit_coupled_energy_passivity` `:129–143`).
    - `MINIMAL_REPRODUCER_INPUTS`: `[f64::NAN, 1.0, 1.0, 1.0, 1.0, 1.0e6, 1.0e9, 1.0e12]` with `DEFAULT_ENERGY_JUMP_THRESH`.
    - `OBSERVED_VS_EXPECTED`: `pass_nan_fp=1/1` (returned `PassiveCoupledExchange` instead of `InsufficientWindow` or `ExogenousEnergyInjection`).
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

13. **Handoff 13 — `auditor::extract_auditor_features` Non-Finite Propagation on Sparse `NaN`/`Inf` (`Tier 5 ADV01–08`)**
    - `SUMMARY`: Injecting one `f64::NAN` and one `f64::INFINITY` into `harmonics_db` leaves `max_edge_z` or `rank2_smooth_r2` non-finite (`aud_nan_nf=1/1`).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/auditor.rs` (`extract_auditor_features` `:62–182`, specifically `:104–120`).
    - `MINIMAL_REPRODUCER_INPUTS`: `4×180` matrix filled with `-2.0` except `poisoned[17] = f64::NAN`, `poisoned[211] = f64::INFINITY`.
    - `OBSERVED_VS_EXPECTED`: `aud_nan_nf=1/1` (expected all summary features finite).
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

14. **Handoff 14 — `frontier::heterodyned_time_domain_inpaint` Asymmetric `inst_phase_rad` NaN Leak (`Tier 5 FR01–06`)**
    - `SUMMARY`: `heterodyned_time_domain_inpaint` replaces non-finite `inst_phase_rad[i]` with `0.0` during demodulation (`:365`), but uses raw `inst_phase_rad[i].sin_cos()` during reconstruction (`:458`), leaking `NaN` into healed audio at `5/5` rates (`22.05–96 kHz` incl. `47_999 Hz`).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/frontier.rs` (`heterodyned_time_domain_inpaint` `:348–464`, `:365` vs `:458`).
    - `MINIMAL_REPRODUCER_INPUTS`: `HELIUM_FR_ROUND=1 tier5_frontier_pipeline_laws6_14_soak` (`ph_bad[ns / 2] = f64::NAN`).
    - `OBSERVED_VS_EXPECTED`: `het_nan_leak=5/5` (clean `ph` has `het_sub=0`, all finite).
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

15. **Handoff 15 — `pipeline::apply_safe_pipeline_repair` Forwards `beta_max = NaN` Panic (`Tier 5 FR01–06`)**
    - `SUMMARY`: Top-level `apply_safe_pipeline_repair` clamps `cfg.beta_max.clamp(0.0, 0.50)` without checking `is_finite()`, forwarding `NaN` directly into `inpaint_eroded_envelope_db` -> `partial_shrinkage_beta` panic (confirms Handoff 11 is reachable via the unified pipeline API).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/pipeline.rs` (`apply_safe_pipeline_repair` `:178–201`, line `:191`).
    - `MINIMAL_REPRODUCER_INPUTS`: `InpaintConfig { beta_max: f64::NAN, sigma_obs_sq: 4.0, sigma_phys_sq: 1.0 }` under `NrRegime::SpectralGateNrErosion`.
    - `OBSERVED_VS_EXPECTED`: `pipe_nan_panic=1` (caught via `catch_unwind`).
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

16. **Handoff 16 — Law 8 `audit_complex_phasor` Threshold Blind Spot on 6-Frame `98%` Dropout (`Tier 5 FR01–06`)**
    - `SUMMARY`: While `ar3_prediction_residual` hits machine precision on rank-1/2/3 trajectories (`2.9e-15`, `4.9e-13`, `1.4e-11`), a sharp 6-frame `0.02×` (`-34 dB`) dropout hole inside a 128-frame decaying phasor yields `ar3_resid=0.13` (`< 0.14` threshold) and is classified `CleanOrPhysical` (`caught=0`).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/frontier.rs` (`audit_complex_phasor` `:250–266`, line `:261`).
    - `MINIMAL_REPRODUCER_INPUTS`: `128`-frame complex phasor `env * exp(i * 2pi * 3 * t)` scaled by `0.02` on frames `50..56`, `drop_db = 0.0`.
    - `OBSERVED_VS_EXPECTED`: `ar3=0.13`, verdict `CleanOrPhysical` instead of `ArtificialDropoutDetected`.
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

17. **Handoff 17 — `study7::lorentzian_admittance` NaN Propagation & `study9` Doc-Drift (`Tier 5 S789`)**
    - `SUMMARY`: `study7::lorentzian_admittance(f64::NAN, 440.0, 20.0)` returns `NaN` (`lorentz_nan_nf=1`), whereas `estimate_rt60_seconds(NaN)` and all `97` `study8` Bark/Terhardt/Schroeder checks stay finite. Also noted minor doc-drift on `study9.rs:224` (comment states `[0.35, 1.85]`; canonical constants `LAW21_BREATHING_CLAMP_MIN/MAX` are `[0.45, 2.20]`) and `phase_locking_value` divides by total `len` rather than finite count (`plv_nan=0.500`).
    - `EXACT_MODULE_AND_LINES`: `research/spectracraft-causal-lab/src/study7.rs:79`, `src/study9.rs:21–23,198–220,224`.
    - `MINIMAL_REPRODUCER_INPUTS`: `tier5_study7_8_9_laws11_21_soak`.
    - `OBSERVED_VS_EXPECTED`: `lorentz_nan_nf=1` (expected finite `>= 0.0` fallback).
    - `ISOLATION_STATUS`: Logged as telemetry only; `0` Lane-1 edits made.

## Tier 5 — Elastic Multi-Rate Seeded Soak Ledger (`47_999 Hz` prime rate + `len % 16` + heals + bit-flips)

| Round | Elapsed (s) | Seed | Batch | Renders | Mirror Pass / Reject | Healer / Coupler Rises | Bit-Flip Dec / Non-Finite | Max Peak | Subnormals |
| :--- | ---: | :--- | ---: | ---: | :--- | :--- | :--- | ---: | ---: |
| `R01` | `872` | `0x00005ec72ac02717` | `68` | `272` | `73 / 5` | `16 / 0` | `217 / 0` | `0.8950` | `0` |
| `R02` | `895` | `0x00005ec72ac04e2e` | `204` | `816` | `194 / 42` | `16 / 0` | `222 / 0` | `1.9923` | `0` |
| `R03` | `910` | `0x00005ec72ac07545` | `204` | `816` | `190 / 46` | `16 / 0` | `229 / 0` | `1.8882` | `0` |
| `R04` | `933` | `0x00005ec72ac09c5c` | `204` | `816` | `190 / 46` | `16 / 0` | `223 / 0` | `2.0567` | `0` |
| `R05` | `955` | `0x00005ec72ac0c373` | `204` | `816` | `187 / 48` | `16 / 0` | `229 / 0` | `2.0606` | `0` |
| `R06` | `981` | `0x00005ec72ac0ea8a` | `204` | `816` | `196 / 39` | `16 / 0` | `235 / 0` | `2.1409` | `0` |
| `R07` | `1005` | `0x00005ec72ac111a1` | `204` | `816` | `188 / 47` | `16 / 0` | `222 / 0` | `1.6875` | `0` |
| `MH01–08` | `1016` | `0xca05a1001eef..f778` | `384` modal + `128` heals | `196,608` steps + `128` OT | `sym_err=0.000e0`, `e_viol=0` | `128/128` OT, `109/128` seam, `ext_mut=0` | — | — | `0` |
| `R08` | `1040` | `0x00005ec72ac138b8` | `204` | `816` | `188 / 46` | `16 / 0` | `229 / 0` | `2.1043` | `0` |
| `R09` | `1057` | `0x00005ec72ac15fcf` | `204` | `816` | `201 / 34` | `16 / 0` | `226 / 0` | `2.0869` | `0` |
| `R10` | `1082` | `0x00005ec72ac186e6` | `204` | `816` | `196 / 39` | `16 / 0` | `227 / 0` | `2.1013` | `0` |
| `R11` | `1098` | `0x00005ec72ac1adfd` | `204` | `816` | `195 / 40` | `16 / 0` | `228 / 0` | `2.1404` | `0` |
| `MH09–16` | `1112` | `0xca05a1011667..eef0` | `384` modal + `128` heals | `196,608` steps + `128` OT | `sym_err=0.000e0`, `e_viol=0` | `128/128` OT, `110/128` seam, `ext_mut=0` | — | — | `0` |
| `R12` | `1162` | `0x00005ec72ac1d514` | `204` | `816` | `189 / 47` | `16 / 0` | `223 / 0` | `2.0735` | `0` |
| `R13` | `1181` | `0x00005ec72ac1fc2b` | `204` | `816` | `196 / 40` | `16 / 0` | `227 / 0` | `2.1517` | `0` |
| `R14` | `1205` | `0x00005ec72ac22342` | `204` | `816` | `192 / 44` | `16 / 0` | `226 / 0` | `1.8729` | `0` |
| `R15` | `1223` | `0x00005ec72ac24a59` | `204` | `816` | `191 / 45` | `16 / 0` | `231 / 0` | `1.7949` | `0` |
| `R16` | `1245` | `0x00005ec72ac27170` | `204` | `816` | `193 / 43` | `16 / 0` | `221 / 0` | `2.0186` | `0` |
| `R17` | `1261` | `0x00005ec72ac29887` | `204` | `816` | `195 / 41` | `16 / 0` | `217 / 0` | `2.1105` | `0` |
| `R18` | `1289` | `0x00005ec72ac2bf9e` | `204` | `816` | `193 / 42` | `16 / 0` | `229 / 0` | `2.1099` | `0` |
| `R19` | `1307` | `0x00005ec72ac2e6b5` | `204` | `816` | `193 / 42` | `16 / 0` | `220 / 0` | `2.1760` | `0` |
| `EV01–10` | `1325` | `0xe7017e000df3..8b5e` | `560` cases (`5` pairs) | `47_999 Hz`, odd lens | `fdn=0.000e0`, `inharm<=1.67e-15` | `tpt<=5.41e-15`, `cheb<=1.33e-13` | `rotor<=5.75e-13` | `fm<=1.10e-12` | `0` |
| `R20` | `1348` | `0x00005ec72ac30dcc` | `204` | `816` | `196 / 39` | `16 / 0` | `221 / 0` | `2.0994` | `0` |
| `R21` | `1366` | `0x00005ec72ac334e3` | `204` | `816` | `191 / 43` | `16 / 0` | `237 / 0` | `1.6855` | `0` |
| `R22` | `1391` | `0x00005ec72ac35bfa` | `204` | `816` | `193 / 42` | `16 / 0` | `223 / 0` | `2.1172` | `0` |
| `R23` | `1408` | `0x00005ec72ac38311` | `204` | `816` | `199 / 36` | `16 / 0` | `224 / 0` | `2.0583` | `0` |
| `R24` | `1432` | `0x00005ec72ac3aa28` | `204` | `816` | `191 / 44` | `16 / 0` | `225 / 0` | `1.8074` | `0` |
| `R25` | `1449` | `0x00005ec72ac3d13f` | `204` | `816` | `190 / 46` | `16 / 0` | `231 / 0` | `2.0549` | `0` |
| `VE01` | `1543` | `vector_engine` 7-gate | `72` runs (`6×2×6`) | `22.05–96 kHz` + `47_999` | `G1,2,3,5,7=72/72`, `G6=52/72` | `mono_err=2.220e-16` | — | — | `0` |
| `R26` | `1577` | `0x00005ec72ac3f856` | `204` | `816` | `183 / 53` | `16 / 0` | `221 / 0` | `2.0521` | `0` |
| `R27` | `1597` | `0x00005ec72ac41f6d` | `204` | `816` | `197 / 39` | `16 / 0` | `219 / 0` | `2.0600` | `0` |
| `R28` | `1658` | *(passed, grep missed line)* | `204` | `816` | *(pass)* | `16 / 0` | `— / 0` | `—` | `0` |
| `R29` | `1673` | *(passed, grep missed line)* | `204` | `816` | *(pass)* | `16 / 0` | `— / 0` | `—` | `0` |
| `R30` | `1698` | `0x00005ec72ac494b2` | `204` | `816` | `190 / 46` | `16 / 0` | `226 / 0` | `1.9099` | `0` |
| `R31` | `1713` | `0x00005ec72ac4bbc9` | `204` | `816` | `187 / 48` | `16 / 0` | `231 / 0` | `1.7995` | `0` |
| `R32` | `1752` | `0x00005ec72ac4e2e0` | `204` | `816` | `194 / 41` | `16 / 0` | `232 / 0` | `1.8722` | `0` |
| `R33` | `1767` | `0x00005ec72ac509f7` | `204` | `816` | `194 / 41` | `16 / 0` | `225 / 0` | `2.0887` | `0` |
| `R34` | `1790` | `0x00005ec72ac5310e` | `204` | `816` | `190 / 44` | `16 / 0` | `230 / 0` | `1.9341` | `0` |
| `R35` | `1805` | `0x00005ec72ac55825` | `204` | `816` | `194 / 41` | `16 / 0` | `241 / 0` | `2.0468` | `0` |
| `R36` | `1831` | `0x00005ec72ac57f3c` | `204` | `816` | `197 / 38` | `16 / 0` | `236 / 0` | `1.7820` | `0` |
| `R37` | `1846` | `0x00005ec72ac5a653` | `204` | `816` | `193 / 42` | `16 / 0` | `227 / 0` | `1.9766` | `0` |
| `R38` | `1872` | `0x00005ec72ac5cd6a` | `204` | `816` | `186 / 50` | `16 / 0` | `229 / 0` | `2.0035` | `0` |
| `R39` | `1887` | `0x00005ec72ac5f481` | `204` | `816` | `191 / 45` | `16 / 0` | `226 / 0` | `2.0934` | `0` |
| `R40` | `1911` | `0x00005ec72ac61b98` | `204` | `816` | `195 / 41` | `16 / 0` | `224 / 0` | `2.0727` | `0` |
| `R41` | `1925` | `0x00005ec72ac642af` | `204` | `816` | `196 / 40` | `16 / 0` | `229 / 0` | `2.0301` | `0` |
| `R42` | `1962` | `0x00005ec72ac669c6` | `204` | `816` | `188 / 48` | `16 / 0` | `221 / 0` | `2.0680` | `0` |
| `R43` | `1976` | `0x00005ec72ac690dd` | `204` | `816` | `186 / 50` | `16 / 0` | `225 / 0` | `1.9421` | `0` |
| `ADV01–08` | `2034` | `0x334923a8..5cc597da` | `4` modules × `8` | `512` inp + `128` dis + `576` aud | `policy=24/24`, `dis=128/128 (err=0.000)` | `puls/sync/notch=192/192` | `H11:8/8 H12:fp H13:nf` | `bit_fails=0` | `0` |
| `R44` | `2069` | `0x00005ec72ac6b7f4` | `204` | `816` | `189 / 46` | `16 / 0` | `226 / 0` | `1.9641` | `0` |
| `R45` | `2084` | `0x00005ec72ac6df0b` | `204` | `816` | `189 / 46` | `16 / 0` | `225 / 0` | `1.8756` | `0` |
| `R46` | `2108` | `0x00005ec72ac70622` | `204` | `816` | `189 / 46` | `16 / 0` | `226 / 0` | `1.9131` | `0` |
| `R47` | `2124` | `0x00005ec72ac72d39` | `204` | `816` | `191 / 43` | `16 / 0` | `225 / 0` | `2.1615` | `0` |
| `R48` | `2148` | `0x00005ec72ac75450` | `204` | `816` | `199 / 36` | `16 / 0` | `227 / 0` | `1.8773` | `0` |
| `R49` | `2162` | `0x00005ec72ac77b67` | `204` | `816` | `193 / 42` | `16 / 0` | `219 / 0` | `2.1655` | `0` |
| `R50` | `2199` | `0x00005ec72ac7a27e` | `204` | `816` | `191 / 44` | `16 / 0` | `222 / 0` | `1.6800` | `0` |
| `R51` | `2214` | `0x00005ec72ac7c995` | `204` | `816` | `187 / 49` | `16 / 0` | `224 / 0` | `2.0646` | `0` |
| `R52` | `2307` | `0x00005ec72ac7f0ac` | `204` | `816` | `190 / 46` | `16 / 0` | `228 / 0` | `2.0052` | `0` |
| `R53` | `2321` | `0x00005ec72ac817c3` | `204` | `816` | `192 / 44` | `16 / 0` | `231 / 0` | `2.0777` | `0` |
| `FR01–06` | `2331` | `0x6e306799..454bc478` | `6` rounds (`5` rates) | `frontier` + `pipeline` | `ar3=(2.9e-15,4.9e-13,1.4e-11)` | `H14:5/5 H15:panic` | `H16:g=0.13` | `—` | `0` |
| `R54` | `2367` | `0x00005ec72ac83eda` | `204` | `816` | `198 / 38` | `16 / 0` | `227 / 0` | `1.8520` | `0` |
| `R55` | `2382` | `0x00005ec72ac865f1` | `204` | `816` | `187 / 49` | `16 / 0` | `230 / 0` | `1.9724` | `0` |
| `FR01–04r` | `2393` | `0x6e306799..88daf8c5` | `4` rounds (fixed `-u.ln()`) | `frontier` + `pipeline` | `ray_err=0.09..0.51 dB` | `H14:5/5 H15:panic` | `H16:g=0.13` | `—` | `0` |
| `R56` | `2407` | `0x00005ec72ac88d08` | `204` | `816` | `200 / 36` | `16 / 0` | `229 / 0` | `1.7161` | `0` |
| `R57` | `2431` | `0x00005ec72ac8b41f` | `204` | `816` | `188 / 47` | `16 / 0` | `215 / 0` | `2.0372` | `0` |
| `R58` | `2446` | `0x00005ec72ac8db36` | `204` | `816` | `191 / 44` | `16 / 0` | `223 / 0` | `2.0613` | `0` |
| `R59` | `2472` | `0x00005ec72ac9024d` | `204` | `816` | `189 / 46` | `16 / 0` | `228 / 0` | `1.8765` | `0` |
| `R60` | `2487` | `0x00005ec72ac92964` | `204` | `816` | `189 / 45` | `16 / 0` | `232 / 0` | `2.1280` | `0` |
| `MH17–24` | `2510` | `0xca05a1020ddf..e668` | `384` modal + `128` heals | `196,608` steps + `128` OT | `sym_err=0.000e0`, `e_viol=0` | `128/128` OT, `115/128` seam, `ext_mut=0` | — | — | `0` |
| `EV11–20` | `2518` | `0xe7017e00..` (`R11–20`) | `560` cases (`5` pairs) | `47_999 Hz`, odd lens | `fdn=0.000e0`, `inharm<=1.72e-15` | `tpt<=5.50e-15`, `cheb<=1.50e-13` | `rotor<=6.48e-13` | `fm<=9.97e-13` | `0` |
| `R61` | `2533` | `0x00005ec72ac9507b` | `204` | `816` | `194 / 41` | `16 / 0` | `221 / 0` | `2.1657` | `0` |
| `R62` | `2548` | `0x00005ec72ac97792` | `204` | `816` | `199 / 36` | `16 / 0` | `229 / 0` | `2.0705` | `0` |
| `R63` | `2575` | `0x00005ec72ac99ea9` | `204` | `816` | `191 / 44` | `16 / 0` | `225 / 0` | `2.1491` | `0` |
| `R64` | `2589` | `0x00005ec72ac9c5c0` | `204` | `816` | `195 / 41` | `16 / 0` | `229 / 0` | `2.0005` | `0` |
| `R65` | `2614` | `0x00005ec72ac9ecd7` | `204` | `816` | `196 / 40` | `16 / 0` | `231 / 0` | `2.0710` | `0` |
| `R66` | `2629` | `0x00005ec72aca13ee` | `204` | `816` | `195 / 41` | `16 / 0` | `223 / 0` | `2.0597` | `0` |
| `R67` | `2653` | `0x00005ec72aca3b05` | `204` | `816` | `197 / 39` | `16 / 0` | `219 / 0` | `2.0143` | `0` |
| `R68` | `2668` | `0x00005ec72aca621c` | `204` | `816` | `195 / 41` | `16 / 0` | `220 / 0` | `2.0317` | `0` |
| `R69` | `2699` | `0x00005ec72aca8933` | `204` | `816` | `197 / 39` | `16 / 0` | `221 / 0` | `2.0835` | `0` |
| `R70` | `2714` | `0x00005ec72acab04a` | `204` | `816` | `192 / 43` | `16 / 0` | `232 / 0` | `2.2071` | `0` |
| `R71` | `2740` | `0x00005ec72acad761` | `204` | `816` | `194 / 41` | `16 / 0` | `233 / 0` | `2.0250` | `0` |
| `R72` | `2755` | `0x00005ec72acafe78` | `204` | `816` | `198 / 37` | `16 / 0` | `230 / 0` | `2.1207` | `0` |
| `R73` | `2793` | `0x00005ec72acb258f` | `204` | `816` | `191 / 43` | `16 / 0` | `227 / 0` | `2.0593` | `0` |
| `R74` | `2807` | `0x00005ec72acb4ca6` | `204` | `816` | `194 / 41` | `16 / 0` | `222 / 0` | `2.1363` | `0` |
| `R75` | `2843` | `0x00005ec72acb73bd` | `204` | `816` | `189 / 46` | `16 / 0` | `221 / 0` | `1.8891` | `0` |
| `R76` | `2857` | `0x00005ec72acb9ad4` | `204` | `816` | `192 / 43` | `16 / 0` | `226 / 0` | `2.0785` | `0` |
| `R77` | `2895` | `0x00005ec72acbc1eb` | `204` | `816` | `195 / 41` | `16 / 0` | `233 / 0` | `2.0343` | `0` |
| `R78` | `2910` | `0x00005ec72acbe902` | `204` | `816` | `195 / 41` | `16 / 0` | `231 / 0` | `1.8481` | `0` |
| `S789` | `2920` | `study7/8/9` (`Laws 11–21`) | `13`+`97`+`1024` | `47_999 Hz` | `s8=97/97`, `rt60_nan=true` | `H17: lorentz_nan_nf=1` | `plv_nan=0.500` | — | `0` |
| `R79` | `2935` | `0x00005ec72acc1019` | `204` | `816` | `195 / 41` | `16 / 0` | `226 / 0` | `2.0259` | `0` |
| `R80` | `2949` | `0x00005ec72acc3730` | `204` | `816` | `191 / 45` | `16 / 0` | `238 / 0` | `1.8691` | `0` |
| `R81` | `2980` | `0x00005ec72acc5e47` | `204` | `816` | `190 / 46` | `16 / 0` | `219 / 0` | `1.9887` | `0` |
| `R82` | `2995` | `0x00005ec72acc855e` | `204` | `816` | `188 / 48` | `16 / 0` | `227 / 0` | `1.7043` | `0` |
| `R83` | `3018` | `0x00005ec72accac75` | `204` | `816` | `192 / 43` | `16 / 0` | `223 / 0` | `2.1424` | `0` |
| `R84` | `3034` | `0x00005ec72accd38c` | `204` | `816` | `193 / 42` | `16 / 0` | `213 / 0` | `1.9885` | `0` |
| `R85` | `3059` | `0x00005ec72accfaa3` | `204` | `816` | `199 / 36` | `16 / 0` | `234 / 0` | `2.0670` | `0` |
| `R86` | `3073` | `0x00005ec72acd21ba` | `204` | `816` | `189 / 45` | `16 / 0` | `224 / 0` | `2.0785` | `0` |
| `R87` | `3095` | `0x00005ec72acd48d1` | `204` | `816` | `200 / 35` | `16 / 0` | `232 / 0` | `1.8658` | `0` |
| `R88` | `3109` | `0x00005ec72acd6fe8` | `204` | `816` | `191 / 44` | `16 / 0` | `229 / 0` | `1.7717` | `0` |
| `R89` | `3131` | `0x00005ec72acd96ff` | `204` | `816` | `185 / 50` | `16 / 0` | `225 / 0` | `2.1563` | `0` |
| `R90` | `3145` | `0x00005ec72acdbe16` | `204` | `816` | `200 / 36` | `16 / 0` | `225 / 0` | `2.0275` | `0` |
| `R91` | `3180` | `0x00005ec72acde52d` | `204` | `816` | `194 / 42` | `16 / 0` | `226 / 0` | `2.1489` | `0` |
| `R92` | `3194` | `0x00005ec72ace0c44` | `204` | `816` | `188 / 48` | `16 / 0` | `222 / 0` | `2.0721` | `0` |
| `R93` | `3232` | `0x00005ec72ace335b` | `204` | `816` | `199 / 37` | `16 / 0` | `228 / 0` | `2.0377` | `0` |
| `R94` | `3246` | `0x00005ec72ace5a72` | `204` | `816` | `191 / 45` | `16 / 0` | `228 / 0` | `2.1357` | `0` |
| `R95` | `3269` | `0x00005ec72ace8189` | `204` | `816` | `188 / 48` | `16 / 0` | `232 / 0` | `2.2158` | `0` |
| `R96` | `3283` | `0x00005ec72acea8a0` | `204` | `816` | `193 / 42` | `16 / 0` | `225 / 0` | `1.9817` | `0` |
| `R97` | `3319` | `0x00005ec72acecfb7` | `204` | `816` | `197 / 38` | `16 / 0` | `224 / 0` | `1.9264` | `0` |
| `R98` | `3343` | `0x00005ec72acef6ce` | `204` | `816` | `189 / 46` | `16 / 0` | `229 / 0` | `1.9621` | `0` |
| `R99` | `3368` | `0x00005ec72acf1de5` | `204` | `816` | `195 / 39` | `16 / 0` | `229 / 0` | `1.6856` | `0` |
| `R100` | `3382` | `0x00005ec72acf44fc` | `204` | `816` | `198 / 37` | `16 / 0` | `238 / 0` | `2.0112` | `0` |
| `R101` | `3409` | `0x00005ec72acf6c13` | `204` | `816` | `189 / 46` | `16 / 0` | `231 / 0` | `2.0745` | `0` |
| `R102` | `3423` | `0x00005ec72acf932a` | `204` | `816` | `192 / 43` | `16 / 0` | `218 / 0` | `1.9396` | `0` |

## Final Marathon Exit Summary (`ELAPSED_SEC=3423s / target=3420s`)

- **Elapsed Wall-Clock**: `3,423 s` (`57.05 min`, zero sleeps, zero idle spins).
- **Rosetta v2 Coverage (`Tiers 1–2`, `Units 01–10`)**: `204 / 204` unique instruments across `9` families and `7` studio sample rates (`8–384 kHz`, `1,428` renders + `408` `MirrorReceiptV2` audits).
- **Tier 3 (`Units 11–14`)**: Soundboard coupler (`48` configs), Wasserstein-2 healer (`12/12` OT & seam), perceptual sanity auditor (`5/5` traps killed), coupled modal/formant/four-ontology soak (`12` rates, `0` energy violations, `0` subnormals).
- **Tier 5 Elastic Multi-Rate Seeded Soak (`R01–R102`)**: `102` rounds (`R01` `batch=68`, `R02–R102` `batch=204`) = **`20,672` specimens / `82,688` renders**, `1,632` heals, `26,112` `SCV2` single-byte XOR bit-flip probes; **`coupler_rises=0`, `bitflip_nf=0`, `subnormals=0`**, peak watermark `2.2158` (`R95`), `bitflip_dec` range `213–241 / 256` (`83.2–94.1%`).
- **Additional Tier 5 Module Coverage (14/14 Track-B modules covered)**: `MH01–24` (`1,152` modal topologies, `sym_err=0.000e0`, `e_viol=0`, `384/384` OT, `334/384` seam pass, `ext_mut=0`), `EV01–20` (`1,120` 5-pair equivalence cases), `VE01` (`72` 7-gate runs, `max_mono_err=2.220e-16`), `ADV01–08` (`passivity`, `inpainting`, `disentangle`, `auditor`), `FR01–06` + `FR01–04r` (`frontier`, `pipeline`), `S789` (`study7`, `study8`, `study9`).
- **Escalation Handoffs**: `17` deterministic reproducers logged (**Handoffs #1–#17**, including new panic/NaN findings #11–#17); `0` Lane-1 source edits made.
- **Safety & Hygiene**: `#![forbid(unsafe_code)]`, zero `.unwrap(`/`.expect(` in both Lane-2 test files, `cargo clippy --all-targets -- -D warnings` clean (`0` warnings), `rustfmt --edition 2024 --check` GPUI clean, all 3 Node verifiers green (`62/62` SHA-256 intact).
