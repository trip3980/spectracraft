# SpectraCraft Empirical Research Ledger, Negative Controls & Promotion Roadmap

**Document ID**: `03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md`\
**Scope**: Complete quantitative record of Studies 1–5 (independent Python experiments; zero production `spectracraft-mono` DSP alterations), verified failure modes, competing explanations, and formal promotion gates into native Rust production.

## 1. Executive Epistemic Status Summary

| Domain / Track | Current Status | Evidence Level | Open / Unverified Boundaries |
| :--- | :--- | :--- | :--- |
| **`spectracraft-mono` 8 Clean Baseline Slots** | 40/40 reports reconciled; 70/70 manifest match | Production disk state verified | Phase 1 `repeat-baseline` Cargo test/clippy/run pending post-timeout execution |
| **Multi-Observation Pluck vs. Pickup Separation** | `34.75 mm -> 18.71 mm` error ($K=1 \to 8$) | Independent Python (`240` guitar recordings) | Fails when pickup changes mid-set; single guitar only |
| **Temporal Asymmetry & Channel Invariance** | `103/240` forward vs. `30/240` reversed; `0` coloration shifts | Independent Python (`240` guitar recordings) | Static & dynamic methods can agree on wrong answer; noise hurts movement (`27` shifts) |
| **Phase-Energy Damage Detection & Partial Repair** | `36/96` strong defects; `0/720` fading false alarms; `237/237` partial repair wins | Independent Python (`4,800` + `720` trials) | Repetition safeguard misses periodic defects (`42 -> 0`); human listening untested |
| **Cross-Instrument Coupling & NR Failure Mode** | 6/6 instruments improved (cents); `298/298` & `208/208` additive repair wins | Independent Python (6 sources + `240` guitar) | Real digital noise-reduction damage worsened `50/56` times under subtractive repair |
| **`Twin String` & Local vs. Complete Repair** | Playable zero-recording WebAudio instrument; Local `53/120` vs. Complete `6/120` under mismatch | Independent Python + Chromium HTML/WAV | Native Rust integration, perceptual listening tests, and formal novelty review open |

## 2. Study-by-Study Quantitative Ledger & Negative Controls

### Study 1: Physical Cause Estimation & Static-Removal Residualization (`SpectraCraft_Physical_Cause_Lab`)

* **Dataset**: `240` real electric guitar recordings across individual and combined pickup configurations.
* **Primary Result**: Removing time-stable spectral characteristics and analyzing residual harmonic evolution improved plucking-position identification from **`32/96` to `41/96`** on combined-pickup recordings.
* **Negative Control / Boundary Condition**: The gain was concentrated in one combined-pickup configuration and **degraded accuracy on individual pickups** (where static spatial-comb notches carry primary $\sin(m\pi x_p/L)$ information).

### Study 2: Temporal Directionality & Contamination Controls (`SpectraCraft_Cause_Controls`)

* **Dataset**: `240` electric guitar recordings.
* **Arrow-of-Time Gesture Identification**:

| Experiment | Correct Plucking-Position Identifications |
| :--- | ---: |
| Average harmonic characteristics (static) | 142 / 240 |
| Harmonic movement alone (forward time) | 103 / 240 |
| Harmonic movement reversed (time-reversed control) | 30 / 240 |

* **Contamination Perturbation Sensitivity** (predictions changed out of `240` recordings):

| Introduced Interference | Average Tone Predictions Changed | Movement Predictions Changed |
| :--- | ---: | ---: |
| Simulated echo | 84 | 10 |
| Added background noise | 3 | 27 |
| Fixed harmonic coloration | 103 | 0 |

* **Critical Epistemic Control**: **Stability $\neq$ Accuracy.** Both methods occasionally converged on the exact same incorrect pluck position when shared unmodeled physical factors dominated.

### Study 3: Natural Decay vs. Artificial Damage & Pulsation Ambiguity (`SpectraCraft_Decay_Study`)

* **Phase & Energy History Detection (`4,800` evaluations on `240` guitar recordings)**:

| Detection Method | Correctly Located Strong Defects |
| :--- | ---: |
| Measuring missing harmonic energy alone | 0 / 96 |
| Examining how energy disappears and returns | 11 / 96 |
| Examining energy movement and phase relationships | 36 / 96 |

* **Faint-Harmonic Safeguard on Naturally Fading Tails (`720` one-second untouched vs. damaged sections)**:

| Measurement | Original Detector | Protected Detector |
| :--- | ---: | ---: |
| False alarms on untouched recordings | 51 | 0 |
| Correctly located artificial losses | 338 | 237 |
| Artificial losses missed | 382 | 483 |

* **Conservative Partial vs. Full Interpolation (`237` protected-detector selections)**:

| Reconstruction Method | Improved (Harmonic-Level Error) | Worsened |
| :--- | ---: | ---: |
| Full interpolation ($\beta = 1$) | 236 | 1 |
| Partial interpolation ($0 < \beta < 1$) | 237 | 0 |

* **Intentional Pulsation vs. Repetition Safeguard (`3 Hz` & `4 Hz` synthetic overtone pulsation)**:

| Sound Characteristic | Before Repetition Safeguard | After Repetition Safeguard |
| :--- | ---: | ---: |
| Intentional pulsation at 3 Hz | 96 false alarms | 0 false alarms |
| Intentional pulsation at 4 Hz | 96 false alarms | 0 false alarms |
| Single artificial defect | 32 detected | 29 detected |
| Repeated artificial defects | 42 detected | 0 detected |

### Study 4: Cross-Instrument Harmonic Relationships, Selective Repair & Causal Intention (`SpectraCraft_Shimmer_Study`)

* **Cross-Instrument Coupled Harmonic Frequency Prediction Error (in cents; lower is more accurate)**:

| Instrument | Traditional Fixed-Pitch Error (cents) | Relationship-Based Prediction Error (cents) |
| :--- | ---: | ---: |
| Violin | 0.53 | 0.24 |
| Soprano | 34.30 | 4.75 |
| Oboe | 8.97 | 0.05 |
| Flute | 14.68 | 0.57 |
| Trumpet | 14.15 | 0.09 |
| Organ | 1.35 | 0.27 |

* **Selective Additive Contamination Repair vs. Digital Noise-Reduction Failure**:

| Experimental Condition | Trials / Attempted | Selected / Repaired | Improved Waveform Accuracy | Worsened Waveform Accuracy |
| :--- | ---: | ---: | ---: | ---: |
| Artificial whistles/shimmers across 6 instruments | 960 trials | 298 selected | 298 | 0 |
| Artificial whistles/shimmers on guitar | 960 trials | 208 selected | 208 | 0 |
| Untouched guitar recordings modified | 240 clean | 0 modified | N/A (100% preserved) | 0 |
| Real digital noise-reduction damage (subtractive repair) | 56 attempted | 56 attempted | 6 | 50 |

* **`One Sound, Two Causes` Demonstration (`SpectraCraft_One_Sound_Two_Causes.wav`)**: Removing an identical coupled shimmering resonance yielded **`+16.4 dB` waveform error reduction** when the resonance was artificial contamination, and **destroyed intended timbral structure** when the resonance belonged to an intentionally coupled instrument design.

### Study 5: Multi-Observation Gesture Disentanglement, Onset vs. Expression, `Twin String` & Model-Mismatch Law (`SpectraCraft_Gesture_Study`)

* **Multi-Observation Pluck vs. Pickup Disentanglement**:

| Observations Sharing Fixed Pickup | Average Finger-Position Error (mm) |
| :--- | ---: |
| One pluck ($K = 1$) | 34.75 mm |
| Two plucks ($K = 2$) | 20.15 mm |
| Four plucks ($K = 4$) | 19.40 mm |
| Eight plucks ($K = 8$) | 18.71 mm |

*(Swapping the pickup between plucks erased most of this gain, confirming equipment-invariance leverage.)*

* **Missing Harmonic Reconstruction (`3,360` experiments across `240` guitar recordings)**:

  * Onset physical estimation reduced missing harmonic-level error from **`4.85 dB` to `3.53 dB`**.
  * Intra-note continuous expression estimation showed **virtually zero gain** from onset parameters alone, confirming onset boundary physics and ongoing human expression are distinct problems.

* **Zero-Recording Coupled-Modal Instrument (`Twin String`)**:

  * Playable browser instrument (`SpectraCraft_Twin_String.html`, verified in Chromium) and 24-second four-regime WAV (`0–6 s` base, `6–12 s` finger shift, `12–18 s` coupled resonance, `18–24 s` secondary resonator solo) synthesized purely from coupled modal ODEs without recordings or trained models.

* **Local vs. Complete Reconstruction Under Physical Model Mismatch (`120` damaged trials per tier)**:

| Accuracy of Physical Assumptions | Local Reconstruction Improved | Complete Reconstruction Improved |
| :--- | ---: | ---: |
| Correct physical assumptions | 120 / 120 | 118 / 120 |
| Small physical discrepancy | 84 / 120 | 36 / 120 |
| Larger physical discrepancy | 53 / 120 | 6 / 120 |

## 3. Ordered Development & Verification Roadmap for Google AI Studio

### Milestone M1 — Close Out Track A Phase 1 (`spectracraft-mono` Repeatability Gate)

* **Objective**: Execute the post-timeout verification steps without changing a single byte of production DSP behavior.
* **Pass Criteria**:
  1. `cargo test --locked --offline -p spectracraft-mono --lib baseline_repeatability` passes `100%`.
  2. `cargo clippy --locked --offline -p spectracraft-mono --lib --bins --tests -- -D warnings` exits with `0` warnings.
  3. `spectracraft-qa repeat-baseline --slot all` verifies all 8 `verified_protected` slots (`40/40` fixtures) and validates `CSB-S6-ROOM-MIKED-TEMPLATE` as `pending_not_verified`.
  4. `STATUS.json`, `RECALL.md`, `LIVING_ROADMAP.md`, `AUDIT_PROGRESS.md`, and `SOURCE-SHA256.json` are reconciled and `npm run verify:manifest` passes.

### Milestone M2 — Cross-Mode Physical Consistency Auditor (Solving the Repeated-Defect vs. 3–4 Hz Pulsation Blind Spot)

* **Objective**: Implement Section 4.4 and Section 9 of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` in the isolated causal lab.
* **Pass Criteria**:
  1. Retain **`0` false alarms** on `3 Hz` and `4 Hz` intentional musical pulsation (`0/96` each) and **`0` false alarms** on `720` fading clean guitar sections.
  2. Recover repeated artificial defect detection from **`0/42` to `>= 25/42`** using rank-2 Prony/beating continuity and cross-harmonic synchronous edge residuals.

### Milestone M3 — Generative Modal Inpainting for Subtractive Digital Noise-Reduction Damage

* **Objective**: Replace subtractive cleanup (`50/56` worsened) with spectral-gating detection + local phase-coherent modal energy inpainting (Section 5.2 & Section 6).
* **Pass Criteria**:
  1. Automatic NR-erosion classifier separates additive tonal interference from spectral-gating erosion with `>= 90%` accuracy on held-out contamination types.
  2. On the `56` digital noise-reduction cases, reduce worsened rate from **`50/56` (`89.3%`) to `<= 5/56` (`< 9%`)** while maintaining **`0/240`** untouched-recording modifications.

### Milestone M4 — Native Rust `O(M_A + M_B)` Coupled-Modal Engine & Cross-Ontology Instrument Workbench

* **Objective**: Port the unconditionally passive Sherman–Morrison trapezoidal coupled-modal solver (Section 8.3 & 8.4) into an isolated Rust module (` zero .unwrap()/.expect()`, real-time allocation-free audio callback).
* **Pass Criteria**:
  1. Deterministic bit-exact repeatability across runs and zero energy blow-up under rapid extreme parameter sweeps (`k_c`, `x_p`, pitch bends, re-picks, formant sweeps).
  2. Four-ontology composable preset test (cello string + glass secondary shell + nonlinear felt-hammer attack + continuous vocal formant expression) renders artifact-free WAVs and interactive browser/desktop controls.

### Milestone M5 — Track B to Track A Promotion Gate (Human Listening & Multi-Guitar Generalization)

* **Objective**: Gate any production `spectracraft-mono` integration on external validity.
* **Pass Criteria**:
  1. Cross-guitar, cross-pickup, and room-miked (`Step S6`) evaluation beyond the original 240-recording guitar dataset.
  2. Blind ABX / MUSHRA-style human listening protocol verifying `perceptual_fidelity` independently of dB/cent metrics.
  3. Explicit user/ontology causal mode selection (`KnownInstrumentRestoration` vs. `ConservativeArtifactOnly` vs. `GenerativeInstrumentDesign`) preventing `One Sound, Two Causes` destruction.