# SpectraCraft Acoustic Research Charter

> **Governing Purpose:** *"Render the stroke, not the pixels."*
>
> **Authority:** This canonical research record preserves the scientific questions, permanent principles (`B1`–`B11`), mathematical controls, pilot evidence, experimental protocols, prior-art obligations, limitations, and execution order so any future session can resume without chat history. Production architecture and build governance live in [`../../.agents/AGENTS.md`](../../.agents/AGENTS.md) and [`../MATH_SPEC.md`](../MATH_SPEC.md).

- **Active checkpoint pointer:** [`../../STATE.json`](../../STATE.json)
- **Experiment registry:** [`EXPERIMENT_REGISTRY.json`](EXPERIMENT_REGISTRY.json)
- **Mathematical specification:** [`../MATH_SPEC.md`](../MATH_SPEC.md)
- **Unified Technical White Paper (Laws 1–30, Zenodo DOI `10.5281/zenodo.25549024`):** [`../../WHITEPAPER.md`](../../WHITEPAPER.md)
- **Protected regressions:** [`../audio-integration/PROTECTED_REGRESSION_REGISTRY.md`](../audio-integration/PROTECTED_REGRESSION_REGISTRY.md)
- **Verification matrix:** [`../audio-integration/VERIFICATION_MATRIX.md`](../audio-integration/VERIFICATION_MATRIX.md)
- **Provisional publication title:** *Deterministic Acoustic Reconstruction Through Adaptive Harmonic Evolution, Excitation Classification, and Stochastic Texture Resynthesis*
- **Provisional subtitle:** *Preserving Individual Musical Performance Identity During the Reconstruction of Digitally Degraded Audio*
- **Publication privacy rule:** Keep unpublished work private. Do not submit, publish, redistribute recordings, or disclose private research externally without explicit authorization.

---

## 1. Three Research Questions & Immediate Milestone

A musician can hear a phrase, carry the hesitation before a note into a new melody, and discard the original tune. Investigate which physical and expressive relationships a workstation can learn and reuse in a similarly selective way while separating the behavior of a sound source, the choices of a performer, the recording chain, and damage introduced along the way.

1. **Reconstruction** *(Production priority)* — Can we regenerate a particular isolated performance, repair supported damage, and preserve the musician's individuality?
2. **Prediction** *(Separate research track)* — Can we predict the audible result of changing a physical gesture before hearing the new recording?
3. **Creation** *(Separate research track)* — Can a musician design and play a new sound from physical parameters and an original gesture without supplying a song or reference recording?

Creative variation MUST NEVER enter faithful single-source reconstruction automatically.

### Immediate Engineering Question (First Milestone)
Can a musician hand SpectraCraft an isolated recording with no pitch or timing hints, save the performance description, close the session, and faithfully regenerate the same performance from that description alone? Prove blind cue replay on one clean string example in a fresh process before expanding the model.

---

## 2. Dated Snapshot & Evidence Reconciliation (No Overclaiming)

- **Reference remote snapshot noted in directive:** GitHub `main` at `36f05e54d147c19cdab7a0d835ca11c5c3f42013` (not verifiable remotely inside this detached workspace — no `.git` directory or remote auth).
- **Local workspace verified state (2026-12-20):**
  - `spectracraft-mono/SOURCE-SHA256.json`: `72/72` matching fingerprints (SHA-256 `7949e508856bc7c4efc7fb50ea664d5ed03459191803b746d6328b8c107f9871`; includes uncompiled `DynamicPerformanceBundle::validate()` / `render-bundle` edits in `measured_harmonics.rs` and `bin/spectracraft-qa.rs`, updated from `3e8b0051...` after manifest refresh). Inventory expanded from `70` to `72` when `baseline_repeatability.rs` and `measured_harmonics.rs` were added; always verify read-only first (`node scripts/verify-source-manifest.mjs`) and explain every inventory change.
  - Lockfiles patched during the security/hygiene pass strictly for `serde_json` `1.0.150 -> 1.0.157` (3 advisories resolved): `Cargo.lock` (`5b9e2932e7bea57b79174c5d8d870a362e50f188ce94ceef323606e75cc5cc2b`), `src-tauri/Cargo.lock` (`fb73db5e752a06c0084e61aca5a44ef53241ebb757709e019a700ed6ef2e47e2`). Frozen qualification contracts unchanged: `criteria.json` (`32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96`), `manifest.json` (`3898076b169c4b0cfbffdd5d29291d5e45ad63ec396e1b171463aa00c4f4b2dd`), `coverage-matrix.json` (`d7cf379e9b2f6edfbff0734ecbbf41347d7e3e46b4fadfb401108f87f8341da6`).
  - **Last completed production baseline:** `record_revision: 19` (`40/40` clean-family baselines across `CSB-STR-01..04`, `CSB-WND-01`, `CSB-BRS-01`, `CSB-KEY-01`, `CSB-VOC-01`; neutral `Profile A0` defaults untouched).
  - **Last completed experimental parity checkpoint:** `record_revision: 22` (`measured_harmonics.rs` native Rust parity, non-circular synthetic generalization, `artifacts/rev22-listening/` package with `V18` strictly `NOT_RUN`).
  - **Partial Revision 23 artifacts present (NOT declared complete):**
    - [`../checkpoints/checkpoint9/rev23-real-first-attempt-rev22.json`](../checkpoints/checkpoint9/rev23-real-first-attempt-rev22.json) (`6d58509ab084d629b14c21b0744737ad33f6c45c4eca44adc26095f2c19f3948`, preserved byte-for-byte) — 17 real CC-BY-4.0 cases run with the **Rev 22 engine**, supplied nominal `--f0`, and script-derived time boundaries (`detect_active_span`, `-45 dB`). Recomputed directly from rows: `17/17` dynamic+texture lower `1/3`-octave LSD than static+no-texture; medians **`5.046 dB`** vs **`14.944 dB`**. **Limitation:** both controls changed simultaneously, so this cannot isolate harmonic motion from texture, prove autonomous discovery, establish listener preference, or compare against the Rev 19 production renderer.
    - First diagnostic case **`tinysol_violin_g3_mf`**: `env_corr = 0.99959`, `ref_centroid_hz = 2434.1`, `cand_centroid_hz = 3628.3` (`+49.06%`), `regime = free_decay`, `interior_drop_db = -11.91`. Must check measurement window, recorded articulation, high-frequency energy distribution, and regime threshold independently. Never tune rules to a filename. Retain piano, voice, and other families as later challenges.
    - [`../checkpoints/checkpoint9/rev23-pamies-vila-kinematics.json`](../checkpoints/checkpoint9/rev23-pamies-vila-kinematics.json) (`e9c4da2ceeb6f39d3128102f8af9d9b682779a0d454fd04d3a04b08f234d1e3c`) — Pàmies-Vilà et al. (2024) Zenodo `10696680` (CC-BY-4.0) 240 fps OptiTrack observations keeping `Human_Player` (77 reversals, 0.2107 m/s median), `Robot_CaseA_tz16mm` (74 reversals, 0.2071 m/s), and `Robot_CaseB_tz15mm` (74 reversals, 0.2069 m/s) separate. Marker positions are directly observed; bow speed, bow-bridge distance, and reversals are derived; **bow normal force/pressure, hair tilt, and rosin friction remain unknown**. Verify synchronization and provenance before linking motion to sound; reserve causal claims for controlled tests.
  - **Remote CI status:** Reference note from directive: GitHub Actions Mono Fast Verify run `50727642216` succeeded; Full CI run `50727642255` was in progress during external review. Refresh both statuses on GitHub for the exact pushed SHA; no remote check can be performed inside this detached workspace.
  - **Active corpus blocker:** `/tmp/spectracraft-corpus/` was wiped on container restart (`0` real WAV files currently present on disk). Real-recording reruns remain `BLOCKED` until approved CC-BY-4.0 recordings are re-acquired with verified hashes.

---

## 3. Permanent Principles (`B1`–`B11`)

Enforced alongside [`../../.agents/AGENTS.md`](../../.agents/AGENTS.md) and [`../MATH_SPEC.md`](../MATH_SPEC.md):
`B1` Preserve the event · `B2` Keep native Rust & GPUI architecture · `B3` Preserve source-free rendering · `B4` Separate shared knowledge, private performance record, and original design · `B5` Model motion through time · `B6` Distinguish observation, inference, and invention · `B7` Protect against false repair · `B8` Keep scientific claims separate · `B9` Learn relationships responsibly · `B10` Preserve continuity · `B11` Prove autonomous reconstruction in separate steps.

---

## 4. Mathematical Controls & Research Leads (External / Pilot — Not Pass Thresholds)

Never use pilot numbers below as pass thresholds or hard-coded exceptions.

1. **A physical gap (triangular pluck).** For an ideal triangular pluck at fraction `p` of a string, displacement coefficients are proportional to `sin(nπp)/n²` up to scale; a point sensor at fraction `q` introduces `sin(nπq)`. Plucking at `1/5`, `1/4`, or `1/3` suppresses corresponding multiples in the ideal model. Test predictions on unseen measurements while varying pickup location independently. Real damping, stiffness, and finite contact width modify these ratios.
2. **A fundamental ambiguity.** In a short linear approximation, `Y(f) = E(f)B(f)R(f) + N(f)`. Excitation, body, room, microphone, and interference can trade off. A 440 Hz carrier amplitude-modulated at 6 Hz with depth 0.6 produces the same waveform as a 440 Hz cosine plus synchronized 434 Hz and 446 Hz cosines of amplitude 0.3. No waveform-only test can always select the historical cause; measure when context resolves ambiguity and when abstention is appropriate.
3. **Motion and perception.** Two tones can share equal whole-clip magnitude spectra while amplitude movements correlate at `+1` or `−1`. Measure cross-band envelope relationships, modulation spectra, timing, phase curvature during analysis, resonance slopes, and harmonic coherence. A vibrating string moving through body resonances may naturally brighten one partial while weakening another. Test steady tones, pitch motion alone, amplitude motion alone, and both together.
4. **Stochastic spectral variance.** Reproduce the reported Rev 22 oracle comparison (`6.664 dB` fine-bin vs `0.430 dB` `1/3`-octave distance) with original settings when available. Under ideal independent exponential bin powers, natural-log power variance is `π²/6`, giving `~5.57 dB` standard deviation per realization and `~7.88 dB` RMS difference between independent realizations. An external 100-trial white-noise demonstration reported `7.876 dB` fine-bin and `0.295 dB` broad-band differences; with 20 Hz volume modulation, broad-band difference rose only to `0.324 dB` while targeted envelope contrast rose from `~0.0025` to `0.5833`. Distinguish known-rate demonstrations from blind search; vary seeds, noise color, windows, overlap, duration, frequency range, floors, resolution, SNR, musical context, and aggregation. Preserve conventional scores alongside proposed auditory measures.
5. **Dynamic synthesis.** Compare `A_k(t) = A(t) c_k(t)` with L2 normalization (`||c(t)||_2 = 1`) and investigate mass, damping, stiffness, and driving force through `m x'' + b x' + k x = F(t)`. Check energy conservation/loss and where linear approximations fail under friction, collisions, coupled resonators, and continuous excitation.

---

## 5. Independent Guitar Pilot Study (External Python Pilot — Pending Replication)

- **Status:** External Python pilot observations only. **Do NOT establish** native SpectraCraft performance, listener preference, or Suno-stem effectiveness.
- **Dataset reference:** `https://github.com/ZulfadhliM/electric-guitar-samples` (reported revision `d9d55a600210e40e6531d4b74891771c0a9a3718`). 240 WAV files from **one guitar**, six open strings, eight pluck positions, five pickup configurations (144 individual pickups + 96 combinations). Multiple files may share performances; never count as independent musicians.
- **Reported external pilot numbers:**
  - Pluck-position classification: `67/144` exact (ideal formula) vs `113/144` exact (same-guitar peer templates); mean position error `35.6 mm -> 10.0 mm`. Unfamiliar guitars, unseen pluck positions, and pickup confounding remain untested.
  - Across `324` predicted natural dips: physics-aware rule flagged `8.6%` untouched / detected `30.9%` deliberately reduced; aggressive typical-level rule flagged `57.7%` untouched / detected `97.8%` reduced.
  - Known-time waveform comparator (reuses audio — NOT source-free): detected `141/144` brief 12 dB losses, `8/144` persistent losses.
  - Blind scan on 96 additional files (9 dB threshold): localized `37/96` strong losses, flagged `19/96` unmodified clips, localized `0/96` mild losses.
  - Retrospective `±50 ms` supplied-marker window on same 96 files: localized `40/96` strong losses, flagged `2/96` unmodified clips (human marker placement unverified).
- **External companion packages to inspect (if supplied; verify hashes & inspect scripts before running):** `SpectraCraft_Acoustic_Research.pdf`, `SpectraCraft_Sound_Lab.zip`, `SpectraCraft_Gesture_and_Damage.pdf`, `SpectraCraft_Gesture_Lab.zip` (currently absent locally — mark independent replication pending).
- **Replication protocol:** Reproduce one small controlled comparison with an unmodified baseline; then test paired blind, accurately marked, deliberately offset, and genuinely user-marked searches with identical audio, damage, score, threshold, evaluator, and sham markers. Report false alarms/clip and /minute, missed events, wrong locations, healthy-region damage, and restoration quality. Separate detection from cue-only repair.

---

## 6. Three Experimental Workstreams

### Reconstruction (`RD-RESEARCH-001`, `RD-RESEARCH-003`)
- Preserve verified Rev 19 renderer and neutral `A0` defaults.
- Verify blind `auto-reconstruct` -> saved `DynamicPerformanceBundle` -> fresh-process `render-bundle` replay (source WAV absent from replay input directory) on clean strings first.
- Compare blind vs assisted under matched synthesis settings (record every hint); then run controlled 4-way (`static/dynamic × texture off/on`) and one-variable ablations (4 vs 16 noise bands, gating, inharmonicity).
- Expand to approved TinySOL, Medley-solos-DB, GuitarSet, VocalSet, and Pàmies-Vilà (`https://zenodo.org/records/10696680`) testing different instruments, players, takes, registers, dynamics, rooms, and overlaps. Keep instrument matching separate from performer matching.
- Controlled damage tests: shimmer, metallic modulation, frequency instability, missing harmonics, phase disturbances, clipping, compression, reduced bandwidth, transient smearing, artificial reverb, combinations — plus difficult clean controls (breath, friction, bow changes, sibilants, cymbals, intentional distortion). Evaluate authorized AI stems separately (no clean ground truth). Compare higher-resolution rendering at matched output rates.

### Prediction (`RD-RESEARCH-004`)
- Freeze predictions before revealing withheld observations.
- Vary pluck location, bow movement, excitation strength, damping, or material one variable at a time. Predict direction, magnitude, and uncertainty; compare against simpler templates.
- Test whether resonant slopes predict which partials brighten during vibrato. Repeat across sensors, players, and instruments. Separate analytical predictions, numerical simulations, and physical measurements.

### Creation (`RD-RESEARCH-005`)
- Run in a separate blank session with no reference audio or saved performance cues accessible.
- Build an original instrument from a physically specified resonator, excitation, and gesture (e.g., tapped and bowed metal body or simplified stable model). Save parameters, units, assumptions, original score, seed, and renders.
- Hold gesture fixed while changing body; hold body fixed while changing gesture. Reproduce the six-note hesitation experiment (95 ms delay before fourth note), transfer to another melody and tempo, compare fixed ms vs beat-relative timing, and separate timing, intensity, and articulation. Treat emotional associations as listener judgments; never infer historical originality from unfamiliarity alone.

---

## 7. Scientific Review, Comparisons & Planned Research Records (`RD-RESEARCH-006`)

- **Core primary literature starting set (record authors, date, title, DOI/URL, method, assumptions, data, signal/phase/noise/learned-parameter use, limitations, overlap):** Serra & Smith (1990), Serra (1997), McAulay & Quatieri, 1999 musical timbre discrimination study, adaptive quasi-harmonic analysis (2016), Engel et al. DDSP (2020), harmonic-plus-noise bandwidth extension (2023), AudioSR — plus inverse acoustics, modal synthesis, physical modeling, source-filter interactions, auditory neuroscience, spectral interpolation, timbre/gesture transfer, musical noise, statistical texture perception, controlled restoration, competing explanations, and negative results. Never fabricate unavailable citations or results.
- **Classification discipline:** Distinguish established science, independent rediscovery, adaptation, original integration, candidate mathematical/experimental novelty, supported contribution, and insufficient evidence. Keep usefulness, novelty, and patentability separate.
- **Comparators (isolated from production, matched inputs/levels):** Unprocessed audio, controlled clean references, standard resampling, conventional restoration, spectral modeling, adaptive sinusoidal approaches, DDSP, neural super-resolution, frozen Rev 19 renderer, and experimental Rust paths. Report unavailable comparisons explicitly.
- **Pre-evaluation discipline:** Define hypotheses, failure conditions, primary measures, acceptance bounds, exclusions, uncertainty, effect sizes, repeats, and multiple-comparison handling. Partition development/validation/untouched by physical instrument, player, session, and provenance. Record first-attempt results before tuning. Start small; expand toward 1,000 recordings only if justified by statistical power and diversity. Consider BS.1116, MUSHRA, ABX, paired preference, hidden anchors, and direct identity matching for human listening (`V18` stays `NOT_RUN` until collected).
- **Planned incremental research record inventory under `docs/research/`** (create substantively as evidence arrives — no empty placeholders):
  - **Active now:** `ACOUSTIC_RESEARCH_CHARTER.md`, `EXPERIMENT_REGISTRY.json`.
  - **Deferred / create when populated with real evidence:** `SCIENTIFIC_NOVELTY_ASSESSMENT.md`, `LITERATURE_REVIEW.md`, `PRIOR_ART_MATRIX.md`, `MATHEMATICAL_DERIVATIONS.md`, `STOCHASTIC_SPECTRAL_VARIANCE.md`, `ACOUSTIC_IDENTITY_PROTOCOL.md`, `CONTROLLED_DEGRADATION_PROTOCOL.md`, `COMPARATIVE_BENCHMARK_PROTOCOL.md`, `STATISTICAL_ANALYSIS_PLAN.md`, `HUMAN_LISTENING_PROTOCOL.md`, `SOUND_FORMATION_AND_GESTURE_PROTOCOL.md`, `CREATIVE_SYNTHESIS_EXPERIMENTS.md`, `RESEARCH_LIMITATIONS.md`, `PUBLICATION_DRAFT.md`.

---

## 8. Execution Order & End-of-Period Report Template

1. Complete and verify Part A governing docs and doc checker (`node scripts/verify-research-docs.mjs`).
2. Save and verify a recoverable checkpoint archive (`SC-CONTINUITY-01`).
3. Run the first unfinished engineering step (fresh-process validated `DynamicPerformanceBundle` replay in `spectracraft-mono`, deterministic string fixture test, 4-way flag check, and 17-case arithmetic check; rerun real CC-BY-4.0 WAVs once approved corpus is present).
4. Keep Python research, Rust compilation, actual Rust rendering, physical measurements, and human listening results separately labeled.
5. End every work period reporting: (a) exact files changed, stable Bible IDs, and section headings; (b) startup path, doc check results, and cold-start recovery outcome; (c) source version, recovery archive location, and remote sync verification status; (d) reproduced vs predicted vs created results with confidence and limitations; (e) strongest alternative explanation, evidence against hypothesis, and next decisive experiment; (f) exact next executable action, unresolved blockers, and unverified work.

---

## 9. Two-Lane Breakthrough Proving Ground & Real-Recording Multi-Family Perceptual Gate (`evolve_gate.rs` + `real_recording_acoustic_guard_and_healer.rs` + `scvec_v2_engine.rs`)

To sustain algorithmic and physical DSP innovation without destabilizing the production Version 1.0 spine, SpectraCraft enforces a strict Two-Lane protocol implemented across [`../../research/spectracraft-causal-lab/src/evolve_gate.rs`](../../research/spectracraft-causal-lab/src/evolve_gate.rs), [`../../research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs`](../../research/spectracraft-causal-lab/src/real_recording_acoustic_guard_and_healer.rs), and [`../../research/spectracraft-causal-lab/src/scvec_v2_engine.rs`](../../research/spectracraft-causal-lab/src/scvec_v2_engine.rs):

1. **Lane 1 — Production Version 1.0 Spine** (`crates/*`, `spectracraft-mono`, `apps/spectracraft-gpui`): Governs user-facing deterministic rendering, session persistence, and cross-platform CI stability under the SHA-256 audit ratchet (`STATE.json -> v1_audit_ratchet`).
2. **Lane 2 — Breakthrough Proving Ground** (`research/spectracraft-causal-lab/`): Isolates candidate mathematical and algorithmic challengers inside `// EVOLVE-BLOCK-START` .. `// EVOLVE-BLOCK-END` delimiters and evaluates every candidate sequentially through five non-bypassable stages:
   - **Stage 0 (Static & Isolation Gate)**: Enforces `#![forbid(unsafe_code)]`, zero non-test `.unwrap()`/`.expect()`, and locked evaluation harnesses.
   - **Stage 1 (4-Distribution & Metamorphic Physics Gate)**: Probes nominal (`D1: 1.0x`), hot chord crest (`D2: 3.0x`), near-silence underflow (`D3: 0.01x`), and polarity-inverted sign-shortcut trap (`D4: -1.0x`) distributions alongside antisymmetry/passivity invariants (`H[n+1] - H[n] <= 1.0e-12`).
   - **Stage 2 (Zero-Allocation & 10,000-Sample Subnormal Tail Gate)**: Verifies zero IEEE-754 `f64` subnormal leaks across extended silence ring-down (`|x| < 1.0e-15 -> 0.0`), preventing 20x–50x x86 microcode stalls.
   - **Stage 3 (Mutation-Kill & Multi-Repetition Timing Gate)**: Separates **mathematically equivalent speedups** (`L_inf <= 1.0e-12` across `D1..D4` AND `>= 1.15x` median speedup, eligible for Lane-1 promotion after `verify_mutant_is_killed` confirmation) from **perceptual challengers** (`L_inf > 1.0e-12`), which must clear Stage 4 before entering `CANDIDATE_AWAITING_EAR_AUDIT` in `EXPERIMENT_REGISTRY.json` and `STATE.json` for human listening sign-off.
   - **Stage 4 (Real-Recording & Multi-Family Perceptual Sanity Gate — Laws 31–34)**: Synthetic cosine/SAV test tones are strictly prohibited as stand-ins for real musical instrument recordings. Before any perceptual challenger or `.scvec v2` renderer can receive `CANDIDATE_AWAITING_EAR_AUDIT`, it MUST pass `PerceptualAcousticSanityAuditor` and reference-free `MirrorReceiptV2` under the specimen's `RosettaAcousticContract` (`CATALOG_204`), rejecting upward `"boing"` spectral-centroid heating (`> 320 Hz/s`), cutoff-aware mid-register lifeless sine collapse, exterior sample mutation outside `[a, b]`, boundary second-difference splice clicks, inter-harmonic valley `"ocean surf"` excess (`> +2.2 dB` on winds/voices, `> +1.2 dB` on plucked/struck strings and pianos), and release-tail `> 4 kHz` squeals.


