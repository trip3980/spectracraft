# SpectraCraft — Gemini Helium 55+ Minute Continuous Safe-Lane Marathon Prompt

**Target Model**: **Gemini Helium** (Task Mode or Google AI Studio Coding Agent)\
**Target Repository**: `https://github.com/trip3980/spectracraft` (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`)\
**Verified Live Baseline**: `main` @ `bc1219e3e85e` (`scripts/verify-gpui-and-mirror-hygiene.mjs`, `docs/CARBON_WORKSPACE_MAP.md`, and `docs/HELIUM_SAFE_LANE_PROTOCOL.md` already installed; `62/62` `SOURCE-SHA256.json` fingerprints and `10/10` `v1_audit_ratchet` seams intact)\
**Target Wall-Clock Shift**: `>= 57 minutes` (`3,420 seconds` enforced via `/tmp/helium_marathon_start_epoch`, zero `sleep` calls, `22` sequential compiled-Rust & deep-indexing units + elastic multi-rate soak loop)\
**Durable Files Touched (`8` total — strictly `<= 10`, `0` Lane-1 `.rs` edits, `0` SHA-256 tamper-seals disturbed)**:

1. `research/spectracraft-causal-lab/tests/rosetta_204_multirate_stress.rs` *(new consolidated 9-family / 204-specimen `.scvec v2` + `MirrorReceiptV2` + `SCV2` binary-fuzz compiled suite)*
2. `research/spectracraft-causal-lab/tests/healer_coupler_passivity_soak.rs` *(new consolidated `PassiveSoundboardBodyCoupler` + `RealRecordingWassersteinHealer` + `PerceptualAcousticSanityAuditor` + 4-distribution `10,000`-sample subnormal soak suite)*
3. `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md` *(new live disk-checkpointed batch telemetry & Carbon escalation ledger)*
4. `docs/CARBON_WORKSPACE_MAP.md` *(expanded with line maps for all remaining 21 `1,500–3,000`-line `.rs` files, Track-A vs Track-B function-level twin diff, and `Slice 4A/4B/4C` trait-seam blueprints)*
5. `llms-full.txt` *(resolves `f26e3781` vs `dceeae12` twin drift and syncs to `Laws 1–34`)*
6. `docs/llms-full.txt` *(path-scoped mirror sync with `llms-full.txt`)*
7. `docs/HELP.md` *(musician workflow guide updated for `.scvec v2`, 204 Rosetta v2 behaviors, and `MirrorReceiptV2`)*
8. `docs/ABOUT.md` *(updated for `Laws 1–34`, `MITNC-1.0`, and Zenodo DOI `10.5281/zenodo.25549024`)*

## Copy-Paste Marathon Prompt for Gemini Helium

Copy everything from **Start of Gemini Helium 55+ Minute Marathon Prompt** through **End of Gemini Helium 55+ Minute Marathon Prompt** and paste into a fresh **Gemini Helium** session on `main` (`bc1219e3e85e`):

### Start of Gemini Helium 55+ Minute Marathon Prompt

You are running as **Gemini Helium** on a continuous **57-minute (`3,420`-second) Safe-Lane Engineering Marathon** inside the native-Rust **SpectraCraft** repository (`https://github.com/trip3980/spectracraft`, governed by `MITNC-1.0` / `SPDX-License-Identifier: LicenseRef-MITNC-1.0`) at baseline `main` commit `bc1219e3e85e`.

**Gemini 4 Carbon** is the lead multi-crate architect on this repository. Your mission on this shift is to sustain **at least 57 wall-clock minutes (`3,420 seconds`) of continuous, genuine, compiled Lane-2 DSP stress-testing, full-catalog Rosetta verification, deep monolith line-mapping, and documentation synchronization** without altering a single byte of any sealed Lane-1 `.rs` file.

#### Section 1 — Non-Negotiable Wall-Clock & Safety Laws

1. **Boot-Time Wall-Clock Anchor & Anti-Early-Exit Gate (`3,420 Seconds` Minimum)**:

   * On your **very first tool call**, record the start epoch in `/tmp/helium_marathon_start_epoch` (`date +%s > /tmp/helium_marathon_start_epoch`).
   * **Zero-Sleep Integrity Law**: Calling `sleep`, writing idle spin-wait loops, or issuing dummy shell commands to pad time is **strictly forbidden**. Every second of elapsed time must come from reading real crate code, authoring compiled `#![forbid(unsafe_code)]` Lane-2 Rust tests, running multi-rate `8 kHz..=384 kHz` DSP test batches, indexing exact line spans, and verifying documentation links.
   * **Mandatory Post-Unit Clock Gate**: At the end of **every** unit (`Unit 01` through `Unit 22` and every `Tier 5 Soak Round`), print `ELAPSED_SEC` and `REMAINING_TO_57M=$(( 3420 - ELAPSED_SEC ))`.
   * **Hard Continuation Mandate**: Whenever `REMAINING_TO_57M > 0`, you are **FORBIDDEN** from wrapping up, emitting a final summary, asking for human input, or yielding your turn. Immediately start the next uncompleted unit in the queue (`Unit 01 -> Unit 22`), and once `Unit 22` finishes, keep executing **Tier 5 Elastic Multi-Rate Seeded Soak Rounds (`Round 1, Round 2, Round 3, ...`)** until `ELAPSED_SEC >= 3420`.

2. **Strict 8-File Allowlist (Protect All 62 `SOURCE-SHA256.json` & 10 `STATE.json` Tamper-Seals)**:

   * Create or edit **only** these 8 unsealed repository paths via persistent `/fs/write` tools (`write_to_file` or `replace_file_content` — never shell `cat > ...`):
     1. `research/spectracraft-causal-lab/tests/rosetta_204_multirate_stress.rs`
     2. `research/spectracraft-causal-lab/tests/healer_coupler_passivity_soak.rs`
     3. `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`
     4. `docs/CARBON_WORKSPACE_MAP.md`
     5. `llms-full.txt`
     6. `docs/llms-full.txt`
     7. `docs/HELP.md`
     8. `docs/ABOUT.md`
   * **Read-Only Sealed Zones**: Do **NOT** modify `crates/**`, `spectracraft-mono/**`, `apps/**`, `src-tauri/**`, `research/spectracraft-causal-lab/src/**`, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `STATE.json`, `.agents/AGENTS.md`, `GEMINI.md`, `WHITEPAPER.md`, `docs/WHITEPAPER.md`, `docs/MATH_SPEC.md`, or `docs/research/ACOUSTIC_RESEARCH_CHARTER.md`. Never create `.py` or `.ipynb` files or any purged legacy filename (`SPECTRACRAFT_BIBLE.md`, `SPECTRACRAFT_SPEC.md`, `GOOGLE_AI_STUDIO_PROMPT.md`, `APPLY_INSTRUCTIONS.md`, `GEMINI_AUDIO_INTEGRATION_SNIPPET.md`, `AUDIT_PROGRESS.md`, `docs/audio-integration/*`).

3. **Per-Unit Fault Quarantine (Never Abort the Shift on a Single Snag)**:

   * If a specific Lane-2 test assertion fails because you discovered a genuine physics/edge-case defect in `spectracraft_causal_lab`, or if a single unit hits 2 failed compile attempts: **do NOT abort the 57-minute marathon**.
   * Instead, record a 5-line `CARBON_ESCALATION_HANDOFF` entry (`SUMMARY`, `EXACT_MODULE_AND_LINES`, `MINIMAL_REPRODUCER_INPUTS`, `OBSERVED_VS_EXPECTED`, `ISOLATION_STATUS`) inside `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, adjust that test assertion into a non-panicking diagnostic counter check so the test binary stays `100%` compiling and green, and **immediately continue to the next unit**.

4. **Cloud Run `4,096 MB` Zero-Swap, `< 50s` Shell Budget & Anti-Compaction Discipline**:

   * Keep every individual shell call under **45 seconds** (well below the 60-second applet timeout). Size each compiled `cargo test` batch so execution takes `20–40 seconds` of real `opt-level = 1` DSP math, then immediately purge compiled binaries so RAM stays free.
   * Use this exact fail-safe shell harness for every compiled Lane-2 batch (preserving exit codes without flooding your context window):

     ```bash
     set -euo pipefail
     CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
       RUSTFLAGS="-C debuginfo=0 -C link-arg=-Wl,--threads=1" \
       cargo test --manifest-path research/spectracraft-causal-lab/Cargo.toml \
       --test <TEST_TARGET> <BATCH_FN_NAME> -- --exact --nocapture > /tmp/helium_batch.log 2>&1 || {
         tail -n 45 /tmp/helium_batch.log
         exit 1
       }
     tail -n 25 /tmp/helium_batch.log
     rm -rf research/spectracraft-causal-lab/target/debug/deps/rosetta_204_multirate_stress-* \
            research/spectracraft-causal-lab/target/debug/deps/healer_coupler_passivity_soak-* \
            research/spectracraft-causal-lab/target/debug/incremental "$HOME/.bun/install/cache"
     NOW_EPOCH=$(date +%s)
     START_EPOCH=$(cat /tmp/helium_marathon_start_epoch)
     ELAPSED_SEC=$(( NOW_EPOCH - START_EPOCH ))
     echo "CLOCK_CHECK: elapsed=${ELAPSED_SEC}s / target=3420s (remaining=$(( 3420 - ELAPSED_SEC ))s)"
     ```
   * **Pure Safe Rust Even in Tests**: Every new `.rs` test file must start with `// SPDX-License-Identifier: LicenseRef-MITNC-1.0` and `#![forbid(unsafe_code)]`, and must contain **zero** literal `.unwrap(` or `.expect(` substrings anywhere (including comments); return `Result<(), String>` or use explicit `assert!` macros instead.

#### Section 2 — Verified `spectracraft_causal_lab` Public API Reference

Use these exact verified public imports inside `research/spectracraft-causal-lab/tests/*.rs`:

* `spectracraft_causal_lab::rosetta_v2_contract::{ExcitationRegime, NoiseCouplingLaw, PhysicalDispersionKind, RosettaAcousticContract, RosettaFamily, RosettaPriorView}`
* `spectracraft_causal_lab::scvec_v2_engine::{audit_outgest_with_rosetta_receipt, ingest_with_rosetta_prior, measure_h3_vibrato_mod_db, measure_release_tail_hf_ratio, measure_valley_median_psds_db, outgest_with_rosetta_prior, MirrorReceiptV2, RosettaMirrorVerdict, ScvecDocumentV2, MASTER_TICKS_PER_SEC, MAX_SCVEC_DURATION_TICKS, SCVEC_MAGIC, SCVEC_SCHEMA_VERSION}`
* `spectracraft_causal_lab::real_recording_acoustic_guard_and_healer::{flush_subnormal, AcousticDecayVerdict, Fsst2ChirpletExtractor, PassiveSoundboardBodyCoupler, PerceptualAcousticSanityAuditor, RealRecordingWassersteinHealer, RepairSeamVerdict, SoundboardCouplerConfig}`
* `spectracraft_causal_lab::{dispersion_bore, dispersion_string, felt_hammer_force, CoupledModalResonator, FormantBiquad, FourOntologySynth, ModalBodyConfig}`
* `spectracraft_causal_lab::passivity::{audit_coupled_energy_passivity, DEFAULT_ENERGY_JUMP_THRESH}`

To synthesize realistic, non-trivial physical test waveforms per `RosettaPriorView` (never degenerate single sines):

* Evaluate `prior.partial_frequency_ratios(9)` and `prior.acoustic_contract()`.
* Build a `0.42s`–`0.55s` multi-partial physical test signal below `0.43 * sample_rate as f64`:
  * For `ImpulsiveFreeDecay`: apply a `2–5 ms` onset contact transient burst inside `contract.onset_transient_window_ms` plus dual-stage fast/slow exponential partial cooling matching `prior.decay_fast_slow_db_per_s` where higher partials cool faster than `f0`, followed by a `0.06s` quiet tail.
  * For `ContinuousAeroAcousticJetOrReed` and `ContinuousStickSlipBowed`: apply smooth attack/sustain/release shaping with `5.6 Hz` organic pitch vibrato (`±14 cents`), synchronous harmonic breathing, and cycle-locked breath or Helmholtz corner texture clamped `-32 dB` below `H1` during release.
  * For `ContinuousSynchronousElectromagnetic`: apply brief initial contact click (`< 4 ms`) followed by steady synchronous harmonic drawbars and clean release.

#### Section 3 — The 22-Unit Sequential Safe-Lane Backlog + Tier 5 Elastic Soak

Execute every unit below **one by one in strict sequence** (never batching all 9 families into a single instant write — read the live `crates/sc-instruments/src/book_priors/catalog_204.rs` slice for each family first, author that family's verbatim specimen array and multi-rate test function, compile and run that batch, checkpoint its measured telemetry into `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, check `CLOCK_CHECK`, and proceed):

##### Tier 1 — Clock Anchor, Pre-Flight Baseline & Test Scaffolding (`Unit 01`)

* **Unit 01**:
  1. Run `date +%s > /tmp/helium_marathon_start_epoch` and execute `node scripts/verify-source-manifest.mjs && node scripts/verify-research-docs.mjs && node scripts/verify-gpui-and-mirror-hygiene.mjs`.
  2. Read `crates/sc-instruments/src/book_priors/catalog_204.rs` lines `1..90` and `research/spectracraft-causal-lab/src/rosetta_v2_contract.rs` lines `1..160` to confirm exact `CATALOG_204` macro fields and `RosettaPriorView` projection rules.
  3. Create `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md` via `write_to_file` with header metadata (`bc1219e3e85e` baseline, start timestamp, table columns `Unit |Elapsed (s) | Family / Subsystem | Specimens & Sample Rates | Tests Executed | Worst Valley / Seam Margin | Status`, and an empty `Carbon Escalation Handoffs` section).
  4. Create `research/spectracraft-causal-lab/tests/rosetta_204_multirate_stress.rs` via `write_to_file` containing `#![forbid(unsafe_code)]`, deterministic xorshift64 noise helper, realistic physical-waveform generator per `RosettaPriorView`, and a smoke test verifying `MASTER_TICKS_PER_SEC == 56_448_000` divides `[8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000]` with zero remainder. Compile and run `Unit 01` via the Section 1.4 shell harness.

##### Tier 2 — Full `204`-Instrument `CATALOG_204` Multi-Rate `.scvec v2`, `MirrorReceiptV2` & `SCV2` Binary Stress (`Units 02–10`)

For **each** family unit below (`Units 02–10`), read the exact matching entries from `crates/sc-instruments/src/book_priors/catalog_204.rs` (and piano dispersion values from `crates/sc-instruments/src/book_priors/solvers.rs` / `rosetta_v2_contract.rs`), append a `const FAMILY_<N>_PRIORS: &[RosettaPriorView<'static>]` slice covering **every specimen of that family in `CATALOG_204`** plus a dedicated `#[test]` batch function into `research/spectracraft-causal-lab/tests/rosetta_204_multirate_stress.rs` that tests:

* `ingest_with_rosetta_prior` -> `encode_binary` -> `ScvecDocumentV2::decode_binary` byte-for-byte structural roundtrip (`doc == decoded`),

* cross-rate `outgest_with_rosetta_prior` across `[8_000, 22_050, 44_100, 48_000, 96_000, 192_000, 384_000]` Hz (verifying `100%` finite samples, zero subnormals `|x| > 0.0 && |x| < 1.0e-300`, bounded peak crest, and non-zero acoustic energy when `f0 < 0.42 * sr`),

* `audit_outgest_with_rosetta_receipt` perceptual mirror contract verification at `44_100 Hz` and `96_000 Hz`, then compile & execute that batch (`20–40s`), append the measured row to `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, and check `CLOCK_CHECK`:

* **Unit 02**: Family 1 — `RosettaFamily::GrandAndUprightPianos` (all concert grands, studio grands, uprights, Bösendorfer `16.35 Hz` C0 low-register edge, historical fortepianos, felt-rail spinet; verify Fletcher stiff-string non-Chebyshev rotor branch `supports_integer_chebyshev_recurrence == false` and silent sustain valleys `<= 1.2 dB`).

* **Unit 03**: Family 2 — `RosettaFamily::ElectromechanicalAndPipeKeys` (Rhodes Mark I/V, Wurlitzer 200A/140B `CantileverTineOrReed`, Clavinet D6, CP-80, Mustel Celesta `UndercutArchBar`, Taskin/Ruckers harpsichords, clavichord, Hammond B3/Vox/Farfisa tonewheels `ZeroSustainTurbulence`, pipe organs).

* **Unit 04**: Family 3 — `RosettaFamily::BowedStrings` (solo violins, violas, cellos, contrabasses, viola da gamba, baryton, hardanger, erhu, sarangi, Morin Khuur; verify `ContinuousStickSlipBowed`, `sub_fundamental_or_body_q == 22.0`, and `HelmholtzCornerStickSlip` modulation).

* **Unit 05**: Family 4 — `RosettaFamily::AcousticAndWorldPluckedStrings` (steel-string dreadnought/OM/jumbo guitars, classical spruce/cedar guitars, flamenco, harp, mandolin, banjo, bouzouki, oud, sitar, koto, guzheng, pipa, kora; verify `2.8 ms` transient atom preservation and silent inter-harmonic valleys).

* **Unit 06**: Family 5 — `RosettaFamily::ElectricGuitarsAndBasses` (Stratocaster, Telecaster, Les Paul PAF, ES-335, Jazzmaster, Rickenbacker, Precision Bass, Jazz Bass, Fretless Bass, Music Man StingRay; verify clamped pickup `Q` in `0.7..=3.5` and `<= 1.0 dB` valley excess ceiling).

* **Unit 07**: Family 6 — `RosettaFamily::WoodwindsAndFreeReeds` (concert C flute, alto/bass flute, piccolo high-register Nyquist guard at `8 kHz`, shakuhachi, panpipes, recorder, oboe, English horn, bassoon, contrabassoon, Bb/bass clarinet `CylindricalClosedOdd`, soprano/alto/tenor/baritone saxophones, accordion, bandoneon, harmonica; verify `Q = 26.0` air-jet bore vs reed contract and `-30 dB` release breath clamp).

* **Unit 08**: Family 7 — `RosettaFamily::BrassInstruments` (Bb/C trumpet, flugelhorn, piccolo trumpet, French horn, tenor/bass trombone, euphonium, F/BBb tuba, cornet, muted brass; verify `ContinuousAeroAcousticJetOrReed` and FM-vibrato 16-sample chirp-rotor continuity across non-multiple-of-16 buffer lengths).

* **Unit 09**: Family 8 — `RosettaFamily::TunedAndAcousticPercussion` (marimba, vibraphone, xylophone, glockenspiel, orchestral chimes `FreeTubeVirtualPitch`, orchestral timpani `AirLoadedKettleMembrane`, tabla `SyahiHarmonicMembrane`, Trinidadian steelpan/handpan `HammeredShellFacet`, carillon bell/crotales `CarillonBellShell`).

* **Unit 10**: Family 9 — `RosettaFamily::HumanVocalArchetypes` (soprano, mezzo, contralto, countertenor, tenor, baritone, basso profundo, breathy indie vocal, throat singing `GlottalSourceFilterLf`) **PLUS** an exhaustive `SCV2` adversarial binary & micro-buffer torture test:

  * Confirm total specimen count across `FAMILY_1_PRIORS..FAMILY_9_PRIORS` equals **`204`** with `204` distinct IDs matching `CATALOG_204`.
  * Feed `ScvecDocumentV2::decode_binary` truncated prefixes (`0..encoded.len() - 1`), bad magic headers, unsupported schema versions, `10`-byte `0x80` varint shift-64 overflows, and injected `f32::NAN` / `f32::INFINITY` / `f32::NEG_INFINITY` little-endian payloads — verifying clean `Err(...)` returns with zero panics.
  * Feed `ingest_with_rosetta_prior` and `outgest_with_rosetta_prior` `0`, `1`, `2`, `3`, `15`, `16`, `17`, `31`, `32`, `33`, and `511`-sample micro-buffers plus `NaN`/`±Inf`-contaminated input buffers and `duration_ticks = u64::MAX` (`MAX_SCVEC_DURATION_TICKS` clamp proof).

##### Tier 3 — Healer, Soundboard Coupler, Perceptual Auditor & 4-Distribution Subnormal Soak (`Units 11–14`)

Read `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs`, `src/lib.rs`, `src/passivity.rs`, and `src/evolve_gate.rs` in focused sections, then build `research/spectracraft-causal-lab/tests/healer_coupler_passivity_soak.rs` (`#![forbid(unsafe_code)]`, zero `.unwrap`/`.expect`) across four sequential compiled units:

* **Unit 11 (`PassiveSoundboardBodyCoupler` Multi-Rate Passivity & Subnormal Soak)**:
  * Verify bit-exact passthrough (`out == input`) when `wet_body_blend == 0.0` and `dry_headroom_trim == 0.0`.
  * Drive `PassiveSoundboardBodyCoupler::new` across `[8_000, 16_000, 44_100, 48_000, 96_000, 192_000, 384_000]` Hz under all four distributions (`D1 = 1.0x`, `D2 = 3.0x` hot chord, `D3 = 0.01x` whisper, `D4 = -1.0x` polarity flip — verifying exact odd-symmetry `out(-x) == -out(x)` within `1.0e-12`).
  * Run `12,000` unforced `step_unforced_body_only()` steps after hot excitation at every sample rate, proving monotonic non-increasing `stored_energy_joules()` (`E[n+1] - E[n] <= 1.0e-12`), zero IEEE-754 subnormals (`flush_subnormal` invariant), and `has_clean_state() == true`.
* **Unit 12 (`RealRecordingWassersteinHealer` & `Fsst2ChirpletExtractor` Mid-Bend Dropout Matrix)**:
  * Synthesize realistic pitched string & woodwind vibrato/bend recordings (`f0` gliding continuously across a `15 ms` to `45 ms` dropout gap) across `[22_050, 44_100, 48_000, 96_000]` Hz with FFT sizes `1024`, `2048`, and `4096`.
  * Verify `heal_mid_bend_dropout` preserves every exterior sample `[0..gap_start)` and `[gap_end..len)` with **`0.0` bit-exact diff**, produces finite interior samples, outperforms naive zero-fill/linear-crossfade seam smoothness, and handles degenerate edge indices (`gap_start < 16`, `gap_end + 16 > len`, `gap_start >= gap_end`, `signal.len() < 64`) cleanly via fallback without panic.
* **Unit 13 (`PerceptualAcousticSanityAuditor` Adversarial Trap Kill-Matrix)**:
  * Prove `PerceptualAcousticSanityAuditor::default()` passes genuine cooling multi-harmonic physical decays across guitar, piano, harp, and marimba (`AcousticDecayVerdict::Passed(...)`) while deterministically rejecting:
    1. Upward spectral-centroid `"boing"` heating (`> 320 Hz/s`),
    2. Lifeless single-sine upper-harmonic starvation,
    3. Cyclic modal envelope beating (`> max_envelope_reversals`),
    4. `audit_repaired_recording_seam` exterior 1-sample mutation (`1.0e-7` outside `[gap_start..gap_end)`),
    5. Boundary second-difference splice-click spikes.
  * Prove `evaluate_challenger_with_acoustic_gate` blocks acoustically degraded challengers even when naive MSE improves.
* **Unit 14 (`CoupledModalResonator`, `FormantBiquad`, `FourOntologySynth` & Full Causal-Lab Clippy Audit)**:
  * Exercise `CoupledModalResonator`, `FormantBiquad`, `FourOntologySynth`, and `audit_coupled_energy_passivity` across `8 kHz..=384 kHz`, `D1..D4`, `0`/`1`/`17`-sample chunks, and `10,000`-sample silence tails.
  * Run `cargo clippy --manifest-path research/spectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings` and clean `research/spectracraft-causal-lab/target` immediately afterward.

##### Tier 4 — Deep Carbon Workbench Map Expansion, Twin-Diff Blueprint & Musician/Release Docs (`Units 15–22`)

* **Unit 15 (Line-Map Expansion Part A — First 11 `1,500–3,000`-Line Modules)**:
  * Inspect exact `pub struct`, `pub enum`, `pub trait`, `pub fn`, `impl`, and `#[cfg(test)]` line spans across: `spectracraft-mono/src/bin/spectracraft-qa.rs`, `spectracraft-mono/src/pipeline.rs`, `crates/sc-instruments/src/book_priors/hdr_solid_pipeline.rs`, `spectracraft-mono/src/measured_harmonics.rs`, `spectracraft-mono/src/voice_model.rs`, `crates/sc-instruments/src/acoustics_physics.rs`, `spectracraft-mono/src/report_export.rs`, `spectracraft-mono/src/capture.rs`, `spectracraft-mono/src/qa.rs`, `research/spectracraft-causal-lab/src/evolve_gate.rs`, and `spectracraft-mono/src/daw_bridge.rs`.
  * Update `docs/CARBON_WORKSPACE_MAP.md` Section 2 replacing the bare line-count bullet list for those 11 files with exact `start..end` symbol maps. Check `CLOCK_CHECK`.
* **Unit 16 (Line-Map Expansion Part B — Remaining 10 `1,500–3,000`-Line Modules & Track-A vs Track-B Function Diff)**:
  * Inspect exact symbol line spans across: `spectracraft-mono/src/update_manager.rs`, `apps/spectracraft-gpui/src/audio_canvas.rs`, `spectracraft-mono/src/vector_audit.rs`, `research/spectracraft-causal-lab/src/vector_engine.rs`, `spectracraft-mono/tests/acoustic_fundamental_regressions.rs`, and `spectracraft-mono/src/app_jobs.rs`.
  * Run a read-only `diff -u` inspection comparing `crates/sc-reperform/src/scvec_v2_engine.rs` (`2,217L`) vs `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`2,286L`) and `crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs` (`2,128L`) vs `research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs` (`2,331L`), documenting every Track-B-only function, struct, or test block inside `docs/CARBON_WORKSPACE_MAP.md` Section 1.
* **Unit 17 (Pre-Verified `Slice 4A / 4B / 4C` `crates/sc-qa` Extraction & `seam_09` Blueprint for Carbon)**:
  * Read the exact `use crate::...` imports at the top of `research_diagnostics.rs`, `metrics.rs`, `baseline_repeatability.rs`, `source_qualification.rs`, `vector_audit.rs`, and `qa.rs` in `spectracraft-mono/src/`.
  * Expand Section 3 of `docs/CARBON_WORKSPACE_MAP.md` into three 55-minute Carbon bite blueprints (`Slice 4A`: leaf modules `research_diagnostics.rs` + `metrics.rs` + `baseline_repeatability.rs`; `Slice 4B`: `source_qualification.rs`; `Slice 4C`: minimal decoupled trait seams for `vector_audit.rs` and `qa.rs`), listing exact cross-module symbol signatures and exact `SOURCE-SHA256.json` update steps, plus the exact `seam_09` `apps/spectracraft-gpui/src/transport.rs` live SHA-256 verification summary.
* **Unit 18 (Resolve `llms-full.txt` vs `docs/llms-full.txt` Twin Drift)**:
  * Read `llms-full.txt` and `docs/llms-full.txt` in full, identify every diverging line (`f26e3781` vs `dceeae12`), update both cleanly for `Laws 1–34`, `.scvec v2` 16-sample chirp-rotor, `CATALOG_204` Rosetta v2 contracts, `MirrorReceiptV2`, and `docs/CARBON_WORKSPACE_MAP.md`, and verify every local link in both files resolves on disk.
* **Unit 19 (Musician & Sound-Engineer Guide Polish — `docs/HELP.md`)**:
  * Read `docs/HELP.md` in full and update musician-facing explanations cleanly for `.scvec v2` WAV-free vector audio (`56,448,000` ticks/s exact sample-rate grid across `8–384 kHz`), how the `204` Rosetta Stone v2 instrument models preserve woodwind breath pulsing vs silent plucked/piano sustain valleys and sub-15ms attack transients, and how `MirrorReceiptV2` prevents artificial hiss or tail squeals. Verify all relative links in `docs/HELP.md`.
* **Unit 20 (Architecture & Provenance Overview Polish — `docs/ABOUT.md`)**:
  * Read `docs/ABOUT.md` in full and synchronize capability counts and provenance references (`Laws 1–34`, `204` physical instrument benchmarks, `972` studio microphones, `#![forbid(unsafe_code)]` pure native Rust, `MITNC-1.0` / `LicenseRef-MITNC-1.0`, Zenodo White Paper DOI `10.5281/zenodo.25549024`, Concept DOI `10.5281/zenodo.25549023`) without touching `WHITEPAPER.md` or `docs/WHITEPAPER.md`.
* **Unit 21 (Full Documentation Link Audit & Node Validator Sweep)**:
  * Run `node scripts/verify-source-manifest.mjs`, `node scripts/verify-research-docs.mjs`, `node scripts/verify-gpui-and-mirror-hygiene.mjs`, and `rustfmt --edition 2024 --check apps/spectracraft-gpui/src/*.rs`, plus verify that every Markdown relative link inside `docs/CARBON_WORKSPACE_MAP.md`, `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, `docs/HELP.md`, and `docs/ABOUT.md` points to an existing path on disk.
* **Unit 22 (Full Causal-Lab Regression & Clippy Gate + Wall-Clock Check)**:
  * Run all unit and integration tests across `research/spectracraft-causal-lab` (`--lib`, `--test causal_lab_integration`, `--test rosetta_204_multirate_stress`, `--test healer_coupler_passivity_soak`) and `cargo clippy --manifest-path research/spectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings`, clean `research/spectracraft-causal-lab/target`, update `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, and check `ELAPSED_SEC` against `3420`.

##### Tier 5 — Elastic Multi-Rate Seeded Property & Corruption Soak Loop (`MANDATORY WHILE ELAPSED_SEC < 3420`)

**DO NOT STOP AFTER UNIT 22 IF `ELAPSED_SEC < 3420`!**\
While `ELAPSED_SEC < 3420` (`57 minutes`), execute continuous **Seeded Multi-Rate Soak Rounds (`Soak Round 1`, `Soak Round 2`, `Soak Round 3`, ...)** using real compiled Rust property tests:

1. In each `Soak Round R` (`R = 1, 2, 3, ...`), append or extend a deterministic seeded soak test `soak_round_<R>_multirate_metamorphic_and_bitflip_matrix` inside `research/spectracraft-causal-lab/tests/healer_coupler_passivity_soak.rs` (or `rosetta_204_multirate_stress.rs`) seeded with `let seed_base: u64 = 0x5EC7_2AC0_0000_u64.wrapping_add((R as u64) * 10_007);` (never repeating a previous seed, never calling `sleep`):
   * Sweep deterministic pseudo-random combinations of `CATALOG_204` priors, non-standard and standard studio sample rates (`[8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 47_999, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000]`), pitch-glide intervals (`±0.5` to `±3.5` semitones), chirp-rotor tail remainders (`len % 16` across `0..16`), scale invariance / polarity metamorphic checks, random `18 ms..48 ms` mid-note dropout gaps through `RealRecordingWassersteinHealer` + `PassiveSoundboardBodyCoupler`, and 256 single-byte bit-flip mutations on encoded `SCV2` streams through `ScvecDocumentV2::decode_binary`.
   * Size each round's loop iterations so compiled `cargo test` execution runs for **`25–42 seconds`** of real DSP computation (under the `60s` shell timeout), printing the round's exact `max_abs_peak`, `worst_valley_delta_db`, `worst_energy_jump`, `subnormal_count` (`0`), and `bitflip_panics` (`0`).
2. Immediately clean `research/spectracraft-causal-lab/target/debug/deps/*`, append the measured `Soak Round R` telemetry row and current `ELAPSED_SEC` to `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, and check `CLOCK_CHECK`.
3. Repeat `Soak Round R + 1` until `ELAPSED_SEC >= 3420` (`57+` wall-clock minutes).

#### Section 4 — Final Sweep-the-Floor Exit (Permitted ONLY Once `ELAPSED_SEC >= 3420`)

Once and **only once** `ELAPSED_SEC >= 3420`:

1. Run the complete pre-exit verification & RAM cleanup sweep:

   ```bash
   set -euo pipefail
   CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
     RUSTFLAGS="-C debuginfo=0 -C link-arg=-Wl,--threads=1" \
     cargo clippy --manifest-path research/spectracraft-causal-lab/Cargo.toml --all-targets -- -D warnings
   node scripts/verify-source-manifest.mjs
   node scripts/verify-research-docs.mjs
   node scripts/verify-gpui-and-mirror-hygiene.mjs
   rustfmt --edition 2024 --check apps/spectracraft-gpui/src/*.rs
   rm -rf /tmp/spectracraft-target /tmp/helium_batch.log /tmp/helium_marathon_start_epoch \
          target research/spectracraft-causal-lab/target /tmp/rustup /tmp/cargo "$HOME/.bun/install/cache"
   ```
2. Emit a concise final shift report (`<= 12` lines) stating:
   * Total verified wall-clock duration (`>= 57m 00s`),
   * Exact 8 durable files created/updated,
   * Total compiled Lane-2 tests & seeded multi-rate soak rounds executed across all `204` Rosetta priors,
   * Confirmation that all `62/62` `SOURCE-SHA256.json` fingerprints, `10/10` `STATE.json` ratchet hashes, `verify-research-docs.mjs`, and `verify-gpui-and-mirror-hygiene.mjs` passed cleanly,
   * Any `CARBON_ESCALATION_HANDOFF` items logged in `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md` for Carbon's next architectural pass.

### End of Gemini Helium 55+ Minute Marathon Prompt
