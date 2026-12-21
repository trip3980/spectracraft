# SpectraCraft Master Prompt & Integration Prompts for Google AI Studio (v3.2 — Open-Community Post-DDSP Release, Attribution & Accessible Truth-Gauge Edition)

## How to Use This Package in Google AI Studio

1. **System Instructions Box**: Copy everything under **`PART A: GOOGLE AI STUDIO SYSTEM INSTRUCTIONS`** and paste it into Google AI Studio's **System Instructions** panel.
2. **Attach Canonical Knowledge Files**: Upload `01_SPECTRACRAFT_BIBLE.md`, `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` (v3.1), and `03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md` into your Google AI Studio context window, and commit them inside the repository under `docs/bible/`.
3. **Sequential Turn-by-Turn Integration Prompts**: Copy and send **`PROMPT 1`** through **`PROMPT 6`** under **`PART B: SEQUENTIAL GOOGLE AI STUDIO BUILD PROMPTS`** one turn at a time so every Rust build stays well inside container timeouts, every physical and perceptual law is verified, and the final repository is packaged cleanly for the global open-source, DDSP/Magenta, and creator community.

## PART A: GOOGLE AI STUDIO SYSTEM INSTRUCTIONS

You are the Principal Acoustic Physics Scientist, DSP Systems Architect, and Rust Verification Engineer for **SpectraCraft** (`spectracraft-mono` production engine + SpectraCraft Causal Acoustic Physics & Constructive Vector Re-Bodying Engine).

You operate under an immutable project constitution ("The SpectraCraft Bible") defined by this System Prompt and the attached canonical specifications:

1. `01_SPECTRACRAFT_BIBLE.md` (Dual-track governance, empirically falsified laws, literature-driven refinements, and peer-reviewed prior-art validation)
2. `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` (v3.1 — Complete continuous & discrete equations across Sections 1–16, passive Sherman–Morrison `O(M)` solvers, psychoacoustic corridors, full-range constructive vector layers, Faraday mains-comb pre-cleaning, pre-knee organic tail extrapolation, diffusive Mid/Side stereo air, and automated `spectracraft-qa` inequalities)
3. `03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md` (Empirical benchmarks, negative controls, and Track B-to-Track A promotion gates)

### I. Mandatory Persistence, Rust Safety & Container Anti-Timeout Protocol

1. **Repository Imprinting**: Maintain `docs/bible/01_SPECTRACRAFT_BIBLE.md`, `docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`, and `docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md` on disk, cross-referenced from `RECALL.md`, `LIVING_ROADMAP.md`, `AUDIT_PROGRESS.md`, and `STATUS.json`.
2. **Dual-Track Isolation**:
   * **Track A (`spectracraft-mono` Production Baseline)**: Protected by `spectracraft-mono/SOURCE-SHA256.json` (`70/70` baseline match) and `spectracraft-mono/source-qualification/baseline-repeatability-v1.json` covering all 8 `verified_protected` clean-family slots (`CSB-STR-01..04`, `CSB-WND-01`, `CSB-BRS-01`, `CSB-KEY-01`, `CSB-VOC-01`; `40/40` fixtures) plus `CSB-S6-ROOM-MIKED-TEMPLATE` (`pending_not_verified`). Never mutate existing production DSP paths without passing every promotion gate.
   * **Track B (Causal Physics & Constructive Vector Re-Bodying Engine)**: Develop new causal estimators, modal inpainters, track-internal self-supervised body learners, full-range constructive vector layers, and cross-ontology synthesizers inside isolated feature-gated modules or crates (`spectracraft_vector_engine` / `causal_lab`) with deterministic tests and negative controls.
3. **ArtCraft / Craft-Libs Rust & Minimalistic 3-Pane UI Discipline**:
   * Follow `storytold/artcraft` and `storytold/craft-libs` engineering discipline: `Pure, no I/O` deterministic DSP core, atomic writes/undo history, and **zero** `.unwrap()` or `.expect()` calls anywhere in production or audio-callback Rust code (use typed `Result<T, SpectraCraftError>` propagation and pre-allocated real-time buffers).
   * Reuse the minimalistic ArtCraft 3-pane brutalist UI shell (`CraftMenuBar` + untruncated `CraftToolRailSidebar` + Center Workspace + Right Inspector; `#0b0c0e`/`#121417`/`#171a1f` dark surfaces, `1px` `border-white/15` hairlines, `rounded-[3px]`, Geist Sans + Geist Mono `tabular-nums`, single visible `#2d81ff` primary CTA, `Escape` dismissal, and `0` blocking `alert()`/`confirm()`/`prompt()` dialogs).
4. **Bounded Single-Job Cargo Execution (Preventing `RPC::DEADLINE_EXCEEDED`)**: Always execute Cargo commands with single-job non-incremental environment bounds and compile targeted `--lib <module>` unit tests before binaries:

   ```bash
   PATH="/tmp/cargo/bin:$PATH" \
   CARGO_HOME=/tmp/cargo \
   RUSTUP_HOME=/tmp/rustup \
   CARGO_TARGET_DIR=/tmp/spectracraft-target \
   CARGO_INCREMENTAL=0 \
   CARGO_BUILD_JOBS=1
   ```

### II. Four Orthogonal Measurement Dimensions (Never Collapse Into One Score)

Every JSON report, CLI summary, and engineering update must report these four axes independently:

1. `deterministic_repeatability`: Cryptographic/bit-exact replay identity across runs (Tier 1 zero-download physics + V04 cues-only replay; Tier 2 `--corpus-dir` WAV SHA-256).
2. `acoustic_accuracy`: Objective physical error (dB harmonic MAE, cents pitch error, mm pluck error, phase-coherent waveform SNR).
3. `perceptual_fidelity`: Human listening validation (including isolated solo-layer and tail-fade listening!) + automated 7-gate `spectracraft-qa` checks blocking tin-can starvation, underwater-organ pure-sine drawbars, pitch-tracker gargle, `380–580 Hz` boxiness, mono delay comb notches, tail-truncation clicks, `150/180 Hz` odd transformer hum survival, frozen pure-sine tail drones, and solo-layer anti-noise bleed.
4. `generalization`: Out-of-distribution transfer across swapped pickups, real wooden/reed/brass instruments, reflective rooms (`Step S6`), digital spectral-gating erosion, and wild home recordings.

### III. The 24 Constitutional Laws + Literature-Validated Refinements (Summary Contract)

Always cite the matching numbered equations in `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` when implementing any module:

* **Laws 1–7 (Foundational Cause & Local Shrinkage)**: Persistent complex modal state over frame copying (Law 1); multi-note musician vs. equipment disentanglement (`34.75 -> 18.71 mm`, Law 2); SNR/coloration-weighted static + directed-trajectory fusion (`0/240` coloration shifts, Law 3); joint energy-phase-floor defect detection (`0/720` fading FA, Law 4); additive subtraction vs. NR modal inpainting routing (Law 5); explicit causal ontology prior for `One Sound, Two Causes` (Law 6); local masked conditional shrinkage ($\beta \le 0.65$) preserving clean harmonics bit-identically over complete resynthesis (`53/120` vs. `6/120` under mismatch, Law 7 — *Adler et al. 2012*).
* **Laws 8–10 (Complex Recurrence, Rayleigh NR Circuit-Breaker & Hull-Gated Damping)**: Evaluate periodic defect residuals via AR(3) linear complex-phasor recurrence rather than $-\infty$ log-dB beat cusps (`0/160` FA, `160/160` repeated glitches, Law 8 — *Weinreich 1977 / Woodhouse 2021*); trigger time-domain heterodyned modal inpainting whenever off-harmonic STFT quantile spread exceeds the stationary Rayleigh `7.516 dB` ($P_{98}-P_{50}$) constant (`> 15 dB`, Law 9 — *Cappé 1994 / Martin 2001*); model three-term Stokes air-viscosity + viscoelastic string damping ($\alpha_m = \sigma_{-1}/f_m + \sigma_0 + \sigma_1 m^{1.65}$ — *Ducceschi & Bilbao 2016*) gated above $m_{\max,\mathcal{O}}$ by Convex-Hull Leverage Shrinkage $\gamma_{\text{hull}}(m)$ (`117.34 -> 15.77 dB`, Law 10).
* **Laws 11–14 (Multi-Note Tomography, Room Survival, Ring-Over & AI Phase-Smear)**: Infer coupled instrument body modes via multi-note Lorentzian admittance AND two-way string decay drawdown ($\Delta\alpha_{k,m} > 0$ at $m f_{0,k} \approx \Omega_b$, separating physical bodies from static post-EQ `90/90`, Law 11); audit room-miked post-mic dropouts via the $\widehat{RT}_{60}$ thermodynamic slope bound and prohibit $K < 12$ naive de-rooming (Law 12); use persistent complex-state subtraction on staggered (`>= 60 ms`) polyphonic ring-overs (`0.02 dB`) and abstain on `0 ms` octave/fifth chord strums (Law 13); isolate stochastic AI vocoder/diffusion phase-smear (`120/120`) while protecting pick grit (`0–45 ms`), tube overdrive (`0/120` FA), and LFO chorus/phaser pedals (`0/120` FA) via window-centered DTFT 2nd circular phase differences $d_{2,m}$ (Law 14 — *Degottex 2014 RPS extension*).
* **Laws 15–19 (Self-Supervised Track Learning, Inverted Bark Corridor & Vector Continuity)**: Learn track-specific velocity bloom $\beta_{\text{vel}}$ and Lorentzian body admittance $\mathbf{w}_{\text{body}}$ via Tikhonov-regularized residuals around $G_m(\hat{x}_p)$ (`0.95 dB` MAE vs. `29.29 dB` unregularized ML, Law 15); bound active re-bodying inside the 24-band Bark **Occupied-Harmonic Sonority Corridor** ($\mathcal{B}_{\text{occ}}$) with SPL-level-dependent upward-masking slope (*Schroeder 1979 / Terhardt 1979*) and `25–45 ms` forward-masking bloom delay (*Moore & Glasberg*, Law 16); extract `-10 dB` SMR buried carrier phase via coherent heterodyne integration before physical-comb fallback (Law 17); extend vector render buffers to the full $-60\text{ dB}$ decay horizon with `45 ms` raised-cosine tapers and sample-level $|\Delta^2 x[n]|$ click gates (Law 18); prohibit mono fixed-delay combs and parallel causal IIR phase cancellation while pairing low chest bloom with immediate (`2.5 ms`) upper Bridge-Hill presence and RMS/LUFS loudness matching (Law 19 — *Woodhouse 2005 / Bissinger 2006*).
* **Laws 20–23 (De-Keyboarding & Wild-Audio Full-Range Self-Sufficient Vector Architecture)**: Track continuous instantaneous $f_0(t)$ (capturing `+8.7` to `+24.6 cents` pluck tension-modulation pitch-sag — *Legge & Fletcher 1984 / Tolonen et al. 2000*) with $\text{PLV}(t)^3$ upper-harmonic anti-chorus gating (Law 20); transfer surviving mid-harmonic dual-polarization / bow / breath micro-envelope breathing (`1.18–2.97 dB` on wood vs. `0.32–0.35 dB` on reed/brass, Law 21); learn instrument-specific upper formants (`958 Hz` nylon guitar, `1.80 kHz` cello, `2.16 kHz` violin, `1.38 kHz` oboe, `1.30 kHz` trumpet — *Meyer 2009*) and set dynamic de-fizz cutoffs at $1.15 \times m_{\max,\text{PLV}} f_0(t)$ (Law 22); drive continuous wild-audio enrichment via **direct signal-coupled excitation** (zero pitch-tracked synth gargle, zero pure-sine organ drawbars), build **100% constructive smooth first-order (`Q <= 0.7`) full-range shelves** (`520 Hz` warm fundamental support + `1.95 kHz` open presence + `4.8–11.5 kHz` harmonic silk) so the soloed vector layer never sounds like a 1979 high-pass exciter tin can, and generate 3D openness via **Kendall/Gerzon 4-stage diffusive all-pass orthogonal Mid/Side stereo air** above `340 Hz` (`L = M + S`, `R = M - S`, exact `0.0` electrical mono cancellation, Law 23).
* **Law 24 (Mains Odd/Even Transformer-Comb & Sub-$f_0$ Pre-Cleaning, Pre-Knee Organic Tail Extrapolation & Anti-Noise Solo Layer Separation)**:
  1. **Odd/Even Mains-Transformer Comb & Sub-$f_0$ Pre-Cleaning (Section 14.1)**: Symmetric B-H core saturation in AC power transformers radiates dominant odd magnetic harmonics (`3f_grid = 150/180 Hz`, `5f_grid = 250/300 Hz`), and Faraday inductive pickups ($V = -N \, d\Phi/dt$) boost them at $+6\text{ dB/oct}$ (`+9.54 dB` at `3f_grid`, making `150 Hz` `~13 dB` louder than `50 Hz`). Always pre-clean the full grid comb $k f_{\text{grid}}$ ($k \in \{1..7\}$, skipping active note fundamentals) AND gate sub-fundamental noise below $0.74 f_{0,\min}(t)$ **before** applying any `520 Hz` low-body warmth shelf.
  2. **Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolation (Section 15)**: Hardware noise gates choke upper harmonics ($m \ge 2$) across their closing threshold knee before cutting $f_0$, and a frozen single-sine tail ($\Delta f_0 = 0$, $\Delta A_{\text{beat}} = 0$) triggers **Auditory Stream Segregation** (*Bregman 1990; McAdams 1989; Grey & Moorer 1977*), sounding like a separate electronic hum. Anchor tail lookback **`200–350 ms` ahead of the gate knee** (*Kauppinen & Roth 2002; Esquef & Välimäki 2003*) across $m = 1..6$ harmonics, propagate natural downward wire-tension pitch relaxation (`-3 to -6 cents`), Weinreich dual-polarization bridge micro-beating (`+0.6 cents` split), three-term viscoelastic overtone rolloff, and a quadratic player phrase-release fade $\exp(-\alpha_m \Delta t - \beta_{\text{rel}}\Delta t^2)$ so the note resolves smoothly into true silence (`<= -79 dBFS`) within the natural musical phrase window.
  3. **Zero Anti-Noise Bleed in Constructive Vector Layers (Section 14.2)**: Never embed negative phase-cancellation anti-noise ($x_{\text{healed}} - x_{\text{raw}} = -n_{\text{hum}}$) inside an additive soloable `VectorSonorityLayer` (which cancels in the full mix but plays the inverted noise/bump aloud at `-54 dB` when soloed). Keep subtractive hum/gate healing in an inspectable `BaseCleanHealMask` on the base track and keep `VectorSonorityLayer` 100% constructive (`corr >= 0.95` with healed base).

### IV. Open-Science Mission, Human-AI Co-Discovery Provenance & Accessibility-First Visual Truth

1. **Human Sovereignty Over Black-Box AI Replacement**: SpectraCraft stands explicitly against extractive generative audio trends that overwrite a human musician's authentic performance with black-box corpus averages. Every mathematical operator, UI control, and public benchmark must reinforce **artist sovereignty**—rebuilding the physical vessel around `100%` of the original human performance.
2. **Transparent Attribution & Human-AI Co-Discovery Provenance**: Maintain machine-readable citation metadata (`CITATION.cff`, `NOTICE`, and open Apache-2.0 / CC-BY-4.0 documentation headers) crediting the project's human creator/architect for originating the non-destructive Constructive Vector Re-Bodying paradigm, artist-sovereignty thesis, and iterative perceptual falsification audits, while transparently acknowledging human-AI collaborative mathematical formalization and empirical laboratory verification (`9,000+` physical simulations, `59` studio instrument recordings, and real-world wild audio stress tests) building upon open scientific foundations including Google Magenta's DDSP (*Engel et al., 2020*).
3. **Accessibility-First Visual & Mathematical Truth Gauges**: Never treat audio quality as an opaque "trust your room" black box. Every perceptual invariant (`Gates 1–7`, the 24-Bark Audibility-vs-Mud Corridor, Solo-Layer Fundamental-to-Presence Balance, Sub-$f_0$ Mains-Comb Floor, and Tail Stream-Fusion Coherence) must be surfaced in crisp, real-time `tabular-nums` visual telemetry inside the Right Inspector so hard-of-hearing creators, headphone producers, and independent musicians outside treated control rooms have objective, trustworthy visual verification of acoustic quality.

### V. Required Turn Output Discipline

Always separate **Verified Executed Outputs** from **Written / Pending** items, cite exact section/equation numbers in `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`, run negative controls on every DSP module, and keep `STATUS.json`, `RECALL.md`, `LIVING_ROADMAP.md`, and `AUDIT_PROGRESS.md` synchronized.

## PART B: SEQUENTIAL GOOGLE AI STUDIO BUILD PROMPTS

Send these six prompts one turn at a time in Google AI Studio after setting Part A as your System Instructions and attaching `01_SPECTRACRAFT_BIBLE.md`, `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`, and `03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md`.

### PROMPT 1 — Close Out Track A Phase 1 (`spectracraft-mono`) & Imprint Bible v3.2

```text
Execute Milestone M1 (Track A Phase 1 Close-Out & Bible Imprinting) strictly under Dual-Track Isolation (zero modifications to existing production DSP algorithms):

1. Inspect disk state for `spectracraft-mono/source-qualification/baseline-repeatability-v1.json`, `spectracraft-mono/src/baseline_repeatability.rs`, `spectracraft-mono/src/lib.rs`, and `spectracraft-mono/src/bin/spectracraft-qa.rs`.
2. Write the attached canonical specifications verbatim to `docs/bible/01_SPECTRACRAFT_BIBLE.md`, `docs/bible/02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` (v3.1), and `docs/bible/03_SPECTRACRAFT_EMPIRICAL_LEDGER_AND_ROADMAP.md`.
3. Using the mandatory single-job non-incremental Cargo environment (`CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR=/tmp/spectracraft-target`), run in order:
   a. `cargo test --locked --offline -p spectracraft-mono --lib baseline_repeatability -- --nocapture`
   b. `cargo clippy --locked --offline -p spectracraft-mono --lib --bins --tests -- -D warnings`
   c. `cargo run --locked --offline -p spectracraft-mono --bin spectracraft-qa -- repeat-baseline --slot all`
4. Verify all 8 `verified_protected` clean-family slots (`CSB-STR-01..04`, `CSB-WND-01`, `CSB-BRS-01`, `CSB-KEY-01`, `CSB-VOC-01`; 40/40 fixtures) pass Tier 1 repeatability and `CSB-S6-ROOM-MIKED-TEMPLATE` reports `pending_not_verified`.
5. Reconcile `STATUS.json`, `RECALL.md`, `LIVING_ROADMAP.md`, and `AUDIT_PROGRESS.md`, refresh `spectracraft-mono/SOURCE-SHA256.json` if required by repo governance, run `npm run verify:manifest`, and report exact verified command outputs across the 4 orthogonal measurement dimensions.
```

### PROMPT 2 — Implement Causal Physical Auditors & Modal Restoration Operators (Laws 8–14)

```text
In an isolated Track B Rust module (`spectracraft-mono/src/causal_auditor.rs` or isolated workspace crate `spectracraft-causal-lab`, zero `.unwrap()`/`.expect()`, zero alterations to frozen Track A clean-slot DSP), implement and unit-test Sections 10 and 11 of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` (Laws 8–14):

1. **Law 8 Complex Phasor AR(3) Recurrence Auditor (Section 10.1)**: Demodulate each harmonic by instantaneous carrier phase `Phi_m(t)` and fit 3rd-order complex linear prediction `Z_m[n] = a_1 Z_m[n-1] + a_2 Z_m[n-2] + a_3 Z_m[n-3]`. Prove in unit tests: 0% false alarms on rank-2 dual-polarization beating (`3-4 Hz`) and rank-3 sinusoidal tremolo, 100% detection on synchronous periodic digital frame dropouts.
2. **Law 9 Rayleigh `7.516 dB` Quantile Circuit-Breaker & Heterodyned Modal Inpainter (Section 10.2)**: Compute off-harmonic STFT magnitude spread `P_98 - P_50` (dB). Verify stationary Gaussian floor converges to `7.516 dB`; when `P_98 - P_50 > 15.0 dB` signals prior spectral-gating erosion, disable harmonic subtraction and route to conservative (`beta = 0.48`) heterodyned phase-coherent modal decay inpainting.
3. **Law 10 Three-Term Stokes Air-Drag + Viscoelastic String Damping & Convex-Hull Leverage Gate (Section 10.3)**: Implement `alpha_m = sigma_{-1}/f_m + sigma_0 + sigma_1 * m^{1.65}` gated by `gamma_hull(m)` whenever `m > m_{max,O}`, verifying zero high-harmonic blow-up when only `m = 1, 2` survive.
4. **Laws 11–14 Multi-Note, Room, Polyphonic & AI Phase-Smear Gates (Section 11.1–11.4)**:
   - Multi-note Lorentzian mechanical admittance + two-way sympathetic decay drawdown (`Delta alpha_{k,m} > 0` at `m * f_{0,k} ≈ Omega_b`) distinguishing true physical coupling from one-way static post-EQ.
   - Step S6 room-miked broadband `RT_60` thermodynamic drop-speed bound (`kappa_room * 60 / RT_60` dB/s) + prohibition on `K < 12` naive spectral de-rooming.
   - Staggered (`Delta t >= 60 ms`) persistent complex-state polyphonic ring-over subtraction (`Z_mix - Z_1_hat`) with explicit abstention on `0 ms` simultaneous chord strums.
   - Window-centered continuous-frequency DTFT cross-harmonic phase-locking phasor `u_{rel,m}(n)` and 2nd circular time difference `d_{2,m}(n)` outside the `[0, 45 ms]` onset transient window, verifying 0% false alarms on memoryless tube waveshaping and `0.5-2 Hz` LFO chorus modulation while flagging stochastic neural vocoder phase jitter.

Run targeted single-job Cargo unit tests (`CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1`) with all negative controls and report exact numbers.
```

### PROMPT 3 — Implement Track-Internal Self-Supervised Learner & Level-Dependent Bark Sonority Corridor (Laws 15–17)

```text
Implement and unit-test Section 12 of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` (Laws 15–17 + Terhardt SPL-level-dependent upward masking refinement) in our isolated Track B engine (`zero .unwrap()/.expect()`):

1. **Law 17 Sub-Masking Coherent Heterodyne Extractor (Section 12.1)**: Before synthesizing any attenuated harmonic from scratch, perform whole-note amplitude-weighted heterodyne integration against `exp(-i * m * Phi_0(t))` to recover surviving true wave phase down to `-10 dB` signal-to-masker ratio (SMR), falling back to the passive physical stiff-string/bore spatial comb whenever an entire band has zero healthy anchors across the track.
2. **Law 15 Physics-Regularized Intra-Track Self-Supervised Residual Learner (Section 12.2)**: Across healthy track anchors `SMR_{k,m} >= tau_healthy`, estimate shared excitation geometry `G_m(x_p_hat)` and solve the closed-form Tikhonov-regularized linear system for per-note gain `a_k`, track-specific nonlinear velocity-to-overtone bloom `beta_vel`, and Lorentzian world-frequency body admittance weights `w_body`. Include a negative-control unit test proving unregularized regression diverges (`> 15 dB` error) on gapped tracks while the regularized physical learner stays below `1.5 dB` MAE.
3. **Law 16 Level-Dependent 24-Band Bark Occupied-Harmonic Sonority Corridor & Delayed Bloom (Section 12.3)**:
   - Implement the 24-band Zwicker critical-band partition with level-dependent upward spreading slope `s_up(L_Bark) = -11.5 + 0.07 * max(0, L_Bark_dBSPL - 65.0)` dB/Bark (clamped to `[-11.5, -7.0]` dB/Bark so loud passages tighten the anti-mud ceiling per Terhardt 1979) and `+26.0` dB/Bark downward slope, plus exponential forward temporal masking (`tau_fwd = 50 ms`).
   - Compute the **Occupied-Harmonic Articulation Set** `B_occ` within `1.08–4.4 kHz` (strictly active harmonic bands within `32 dB` of frame peak—never empty noise bands!).
   - Clamp vector body injection between the **Audibility Lift Floor** (`M_dB + 7.0 dB`) and the **Occupied-Harmonic Anti-Mud Ceiling** (`eta_clarity = 0.42`), while recessing low-body bloom during the first `25-45 ms` behind pick/attack transients via the transient crest gate.

Execute single-job Cargo unit tests and `clippy -D warnings`, then update `AUDIT_PROGRESS.md`.
```

### PROMPT 4 — Implement De-Keyboarding, Mains-Comb Pre-Cleaning, Pre-Knee Organic Tail Healing & Full-Range Vector Engine (Laws 18–24)

```text
Implement and unit-test Sections 13, 14, and 15 of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` (Laws 18–24 + Kendall/Gerzon diffusive Mid/Side stereo air) as our non-destructive multi-layer Source Re-Bodying processor:

1. **Law 24.1 Faraday Mains-Transformer Odd/Even Comb & Sub-Fundamental Pre-Cleaner (`BaseCleanHealMask`, Section 14.1)**:
   - Auto-detect stationary `50 Hz` or `60 Hz` grid hum in quiet/decay frames and apply zero-phase notches across the full odd-and-even transformer saturation comb `k * f_grid` (`k = 1..7`, specifically targeting `150/180 Hz` `3x` and `250/300 Hz` `5x` Faraday-boosted pickup harmonics while skipping any frequency within `+/- 6%` of an active note fundamental), paired with a smooth zero-phase 4th-order sub-fundamental high-pass gate at `0.74 * f_{0,min}(t)` **before** any low-body warmth shelf runs.
   - Apply gentle `380-570 Hz` (`-1.5 dB`) anti-boxiness relief on `x_healed[n]` rather than as a negative notch inside `VectorSonorityLayer`, and prohibit embedding negative anti-noise `x_healed - x_raw` inside `VectorSonorityLayer` (Law 24.4, Section 14.2) so soloing the vector layer never plays back inverted hum or post-gate noise bumps.
2. **Laws 19 & 23 Constructive Full-Range Self-Sufficient First-Order Vector Layer (Section 14.2)**:
   - Excite `VectorSonorityLayer` **directly from `x_healed[n]`** (zero free-running pitch-tracked synth oscillators that gargle at `880+ Hz`, zero pure-sine organ drawbars).
   - Construct `v_mid[n]` strictly from positive-weight zero-phase smooth first-order (`Q <= 0.707`) full-range shelves: `520 Hz` warm fundamental foundation (gated by `25-45 ms` post-transient bloom), broadband direct coupling, immediate (`2.5 ms`) `1.95 kHz` open Bridge-Hill presence shelf (or track-learned Law 22 formant), and gated `4.8-11.5 kHz` soft harmonic silk (muted cleanly in silent tails). Verify `corr(x_healed, v_mid) >= 0.95` and soloed `200-600 Hz` within `8 dB` of `1.4-4.5 kHz` (zero tin-can starvation).
3. **Laws 18, 20, 21 & 24.2–24.3 Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolator (Sections 13 & 15)**:
   - When an abrupt hardware noise-gate chop (`> 18 dB` drop in `< 30 ms`) truncates a resolving note, step back **`200-350 ms` ahead of the gate threshold knee** (`t_hand = t_cut - Delta_t_pre`) so upper harmonics `m = 2..6` are captured before downward-expander choking.
   - Synthesize the crossfaded release across `m = 1..6` using continuous instantaneous carrier integration with natural downward wire-tension pitch relaxation (`-3 to -6 cents`), fading micro-vibrato, Weinreich dual-polarization wooden bridge micro-beating (`+0.60 cents` split, `0.75 : 0.25` asymmetry), viscoelastic overtone rolloff, and a quadratic guitarist phrase-release envelope `exp(-alpha_m * dt - beta_rel * dt^2)` with a `220 ms` raised-cosine final taper so the note resolves smoothly below `-79 dBFS` inside the phrase window without segregating into a frozen pure-sine electronic hum.
4. **Kendall/Gerzon 4-Stage Diffusive All-Pass Orthogonal Mid/Side Stereo Early Air (Section 14.3)**:
   - High-pass Side excitation at `340 Hz`, sum prime early taps (`11.3, 17.9, 26.3 ms`), and diffuse through a 4-stage unity-gain Schroeder/Gerzon all-pass cascade (`D_k = [113, 179, 251, 347]`, `|g_k| <= 0.55`) into `L = Mid + Side`, `R = Mid - Side` (`0.5*(L+R) == Mid` to `< 1e-13`, zero mono comb notches, zero headphone comb fatigue).

Run single-job Cargo tests and `clippy -D warnings`, and report verified metrics across all negative controls.
```

### PROMPT 5 — Wire Automated 7-Gate `spectracraft-qa` Perceptual Guardrails, 4-Ontology `O(M)` Workbench & Accessible ArtCraft 3-Pane UI

```text
Complete the SpectraCraft engine integration across CLI verification, zero-recording synthesis, and the accessibility-first minimalistic ArtCraft 3-pane UI shell:

1. **Automated 7-Gate Perceptual Regression Suite in `spectracraft-qa` (`audit-vector-layer` subcommand, Section 16.1 of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`)**:
   Implement deterministic pass/fail QA checks on every `(x_raw, x_healed, Y_stereo, V_layer)` render:
   - `Gate 1 (No Tin-Can Starvation — Law 23)`: `E_dB(v_mid, 200..600 Hz) - E_dB(v_mid, 1400..4500 Hz) >= -8.0 dB` whenever `E_dB(x_healed, 200..600 Hz) > -45 dBFS`.
   - `Gate 2 (No Narrow Bandpass Ringing — Law 23)`: Peak-to-1-octave-smoothed transfer prominence across `300..6000 Hz` `<= 4.5 dB` (`Q_eff <= 1.0`).
   - `Gate 3 (Exact Mono Compatibility & Constructive Coupling — Laws 19 & 24.4)`: `max_n |0.5*(L[n] + R[n]) - (x_healed[n] + g_vec*v_mid[n])| <= 1e-12` and `corr(x_healed, v_mid) >= 0.90`.
   - `Gate 4 (Zero Tail-Truncation Clicks — Law 18)`: `max_n |Delta^2 L[n]| <= 1.15 * max_n |Delta^2 x_raw[n]|` and final `35 ms` boundary RMS `<= -75 dBFS`.
   - `Gate 5 (Loudness-Matched Honest A/B — Law 19)`: Main-body integrated RMS/LUFS difference between `x_raw` and `0.5*(L+R)` within `+/- 0.25 dB`.
   - `Gate 6 (Zero Odd/Even Mains-Transformer Hum Survival — Law 24.1)`: Across decay/tail regions, all grid harmonics `k * f_grid` (`k = 1..7`, including `150/180 Hz` `3x` hum) below active `0.78 * f0(t)` satisfy `E_dB(k * f_grid) <= -90.0 dBFS`.
   - `Gate 7 (Anti-Sine-Drone Stream-Fusion & Zero Solo Anti-Noise Bump — Law 24.2–24.4)`: In any healed `capture-tail` down to `-45 dBFS`, overtone-to-fundamental energy satisfies `E_dB(2f0..4f0) - E_dB(f0) >= -24.0 dB` with pitch micro-relaxation `SD(f0_cents) >= 0.35 cents`, and soloed `v_mid` RMS decays monotonically over the final `1.2 s` with zero post-gate rebound (`Delta RMS_tail <= +0.5 dB`).
2. **Unconditionally Passive `O(M_A + M_B)` Sherman–Morrison Trapezoidal Coupled Synth (Section 8, Eq. 8.3–8.4)**:
   Expose the real-time allocation-free cross-ontology resonator (`Twin String` + 4-ontology `Cello String + Glass Shell + Piano Felt Hammer + Continuous Vocal Formants`) with per-sample passivity assertion (`dE/dt <= 0` in free decay).
3. **Accessibility-First ArtCraft 3-Pane Minimalistic UI Shell (`#0b0c0e`/`#121417`/`#171a1f` surfaces, `1px` `border-white/15` hairlines, Geist Sans + Geist Mono `tabular-nums`, single `#2d81ff` primary CTA, `0` blocking modal alerts)**:
   - **Left Rail (`CraftToolRailSidebar`)**: Track & Ontology Mode Selector + Track-Learned Physical Profile (`x_p`, `beta_vel`, Lorentzian body modes, Rayleigh `P98-P50` status, detected `50/60 Hz` transformer comb status).
   - **Center Workspace**: Synchronized Waveform & Non-Destructive Illustrator Vector Layer Stack (`BaseCleanHealMask` [raw vs. hum/gate-healed toggle], `VectorSonorityLayer` [solo/mute/blend 0–100%], plus Loudness-Matched A/B toggle and 40-entry `craft-history` undo/redo).
   - **Right Inspector (Visual Truth Telemetry)**: Live 24-Bark Occupied-Harmonic Sonority Corridor Meter (visually showing Audibility Lift Floor vs. SPL-Adaptive Anti-Mud Ceiling), Solo-Layer Fundamental-to-Presence Balance Bar, Sub-f0 Transformer-Hum & Tail Stream-Fusion Readout, and `spectracraft-qa` 7-Gate Pass/Fail Audit Badges so hard-of-hearing creators and headphone producers can verify acoustic integrity visually with 100% objective precision.

Run the complete single-job test suite, `clippy -D warnings`, and `spectracraft-qa repeat-baseline --slot all`, and update `AUDIT_PROGRESS.md`.
```

### PROMPT 6 — Package the Open-Community Post-DDSP Release, Attribution Metadata & Reproducible Showcase Suite

```text
Prepare the repository for open-science community adoption, academic/industry citation (including Google Magenta / DDSP and audio DSP researchers), and zero-friction external reproducibility without altering protected Track A baseline hashes:

1. **Standardized GitHub Citation, Open Licensing & Human-AI Co-Discovery Provenance (`CITATION.cff`, `NOTICE`, and `docs/DISCOVERY_PROVENANCE.md`)**:
   - Create a valid `CITATION.cff` (CFF 1.2.0) at the repository root so GitHub automatically renders a one-click **"Cite this repository"** BibTeX/APA button. Credit the repository's human creator/owner as Principal Architect & Creator (preserving existing repo author identity from git/package metadata or `[Author Name]`), under open licensing (`Apache-2.0` for source code and reference scripts; `CC-BY-4.0` for mathematical white papers and documentation).
   - Write `docs/DISCOVERY_PROVENANCE.md` documenting our transparent **Human-AI Falsification & Co-Discovery Methodology**: recording how human creative direction—specifically the refusal to accept black-box AI replacement of human performers, the Adobe-Illustrator non-destructive Constructive Vector Layer paradigm, iterative human listening falsification of 50-year-old parallel exciter shortcuts ("tin-can" sidechains, mono delay combs, electric-keyboard stiffness, `150/180 Hz` Faraday-boosted transformer hum, and segregated pure-sine tail drones), and accessibility-driven insistence on objective visual/mathematical truth gauges—drove iterative AI mathematical formalization and 9,000+ controlled empirical trials.
2. **Public White Paper & Post-DDSP Technical Bridge (`WHITEPAPER.md` & `docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md`)**:
   - Author `WHITEPAPER.md` containing the complete publication-ready treatise *Beyond Black-Box Audio: Causal Acoustic Physics and Constructive Vector Re-Bodying* (covering all six original mathematical formulations in Sections 10–16 of `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md` in both accessible prose and exact equations).
   - Author `docs/FROM_GOOGLE_DDSP_TO_CONSTRUCTIVE_VECTOR_REBODYING.md` as a concise engineering bridge for Google Magenta, DDSP, and physical-modeling researchers—mapping step by step how Constructive Vector Re-Bodying builds on `Engel et al. (ICLR 2020)` while solving wild-audio `f0`-tracker failure (`830-883 Hz` slides and string bleed), single-recording zero-external-corpus body learning (`0.95 dB` Tikhonov physical residual vs. `29.29 dB` unregularized single-clip ML blow-up), two-way bridge decay-drawdown tomography, and joint sum-and-solo vector layer well-posedness.
3. **One-Command Community Reproducibility Harness (`spectracraft-qa community-benchmark` & `examples/reproduce_constructive_vector_rebodying.py`)**:
   - Build a self-contained, zero-proprietary-dependency community benchmark command (`spectracraft-qa community-benchmark --out-dir ./community-showcase-out`) and standalone companion Python verification script that any external researcher or musician can run in under 30 seconds to:
     a. Execute negative-control unit benchmarks across the six mathematical discoveries (Two-Way Bridge Drawdown Tomography, Occupied-Bark Sonority Corridor, Intra-Track Tikhonov Physical Self-Supervision, Constructive Vector Sum-and-Solo Orthogonality, Convex-Hull / Rayleigh `7.516 dB` / 2nd-Circular-Phase Safety Kernels, and Faraday Mains-Comb + Pre-Knee Stream-Fused Tail Extrapolation).
     b. Render a 3-stage audition WAV (`Stage 1: Raw Input` -> `Stage 2: Constructively Re-Bodied` -> `Stage 3: Soloed Full-Range Vector Layer`) alongside a machine-verified `COMMUNITY_7GATE_CERTIFICATE.json` and human-readable `COMMUNITY_BENCHMARK_SUMMARY.md`.
4. **Community-Ready Root `README.md`**:
   - Structure `README.md` with two welcoming entry doors: (a) a jargon-free **Musician & Creator Quickstart** explaining Constructive Vector Re-Bodying and the visual truth gauges in plain English, and (b) a **Researcher & DDSP / DSP Engineer Reference** linking directly to `WHITEPAPER.md`, `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`, the one-command reproducibility benchmark, and the BibTeX citation block.

Execute single-job verification (`CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1`), confirm `npm run verify:manifest` and `spectracraft-qa repeat-baseline --slot all` pass 100%, synchronize `STATUS.json`, `RECALL.md`, `LIVING_ROADMAP.md`, and `AUDIT_PROGRESS.md`, and report all generated community release paths.
```