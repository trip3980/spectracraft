# SpectraCraft Study 6: Frontier Discovery Addendum & Laws 8–10 for Google AI Studio

**Document ID**: `04_SPECTRACRAFT_FRONTIER_DISCOVERY_ADDENDUM.md`\
**Status**: Executed Independent Python Simulation & Synthesis Benchmarks (`2,000` controlled physical trials + `44.1 kHz` zero-recording 4-ontology synthesis; real multi-guitar corpus validation & human listening remain open)\
**Companion Code & Audio**: `spectracraft_frontier_lab.py`, `SpectraCraft_CelloGlassPianoVoice_Hybrid.wav`, `SpectraCraft_NR_Erosion_Modal_Inpainting_Demo.wav`

## 1. Why Study 6 Was Conducted

Studies 1–5 left four critical engineering blockers standing between experimental discovery and Google AI Studio development:

1. **The Repetition Blind Spot (Study 3)**: Vetoing `3–4 Hz` envelope periodicity eliminated `96/96` false alarms on intentional musical pulsation, **but dropped repeated artificial defects from `42` detected to `0`**.
2. **The Digital Noise-Reduction Catastrophe (Study 4)**: Subtractive cleanup **worsened `50/56` (`89.3%`)** of recordings damaged by real digital noise reduction (spectral gating).
3. **The Intra-Note Expression Stagnation (Study 5)**: Estimating note-onset physics lowered onset harmonic error (`4.85 dB -> 3.53 dB`) **but failed to predict changing human expression mid-note**.
4. **Cross-Ontology Zero-Recording Synthesis & Dynamic Passivity Auditing (Study 5 Vision)**: Combining four distinct physical ontologies (*cello string vibration + glass shell resonance + piano felt-hammer attack + human vocal-tract responsiveness*) in an unconditionally stable $O(M)$ real-time solver and testing dynamic energy-balance auditing on `One Sound, Two Causes`.

## 2. Four New Discoveries & Exact Quantitative Results

### Discovery 1: The Log-Decibel Beating Cusp Trap & Complex Phasor AR(3) Resolution (`960` Trials)

When testing why envelope curvature detectors struggle on coupled instruments, we uncovered a mathematical trap: **in decibel space ($20\log_{10}|Z_m(t)|$), genuine two-mode sympathetic beating plunges into sharp $-\infty$ logarithmic cusps at every destructive beat node**, causing a log-dB second-derivative detector to falsely accuse **`160 / 160` (`100%`)** of clean coupled-beating notes of being digital dropouts.

Switching out of decibels into the **instantaneous-$f_0$-demodulated linear complex phasor** $Z_m[n] \in \mathbb{C}$ resolves the trap: both two-mode passive beating (rank-2 damped exponential sum) and sinusoidal expressive tremolo (rank-3 carrier + upper/lower sidebands) obey an exact **3rd-order homogeneous complex linear recurrence** $Z_m[n] = a_1 Z_m[n-1] + a_2 Z_m[n-2] + a_3 Z_m[n-3]$ with zero non-nodal phase slips, whereas digital frame/packet dropouts violate low-rank complex recurrence and jump phase outside amplitude nodes.

| Experimental Condition (`160` Trials Each) | Study 3 Base Detector | Study 3 + Repetition Veto | Naive Log-dB Curvature Detector | New Complex Phasor Physical Auditor |
| :--- | ---: | ---: | ---: | ---: |
| Untouched natural decay | 0 / 160 | 0 / 160 | 0 / 160 | **0 / 160** |
| Coupled two-mode beating (`3–4 Hz`) | 160 / 160 (FA) | 0 / 160 | 160 / 160 (FA) | **0 / 160** |
| Vibrato across sharp resonance (`3–4 Hz`) | 160 / 160 (FA) | 0 / 160 | 0 / 160 | **0 / 160** |
| Expressive sinusoidal tremolo (`3–4 Hz`) | 160 / 160 (FA) | 0 / 160 | 2 / 160 (FA) | **0 / 160** |
| **Repeated digital dropouts (`3–4 Hz`)** | 160 / 160 | 50 / 160 | 160 / 160 | **160 / 160** |
| *Negative Control*: Smooth phase-locked `4 Hz` sinusoidal ducking | 160 / 160 | 0 / 160 | 0 / 160 | **0 / 160** |

**Fundamental Limit Confirmed**: Smooth phase-preserving sinusoidal DAW compressor/sidechain ducking (`0/160`) is algebraically isomorphic to rank-3 expressive tremolo ($Z_m(t)\cdot[1 - \frac{d}{2}(1 - \cos\Omega t)]$) and cannot be separated without multi-track or attack-transient priors.

### Discovery 2: Flipping the Digital Noise-Reduction Failure via the Universal Rayleigh `7.52 dB` Quantile Law (`480` Trials)

In any natural stationary Gaussian studio floor, off-harmonic STFT magnitudes follow a **Rayleigh distribution** whose $P_{98} - P_{50}$ decibel gap is an exact physical constant independent of gain or EQ tilt:

$$
\Delta_{\text{Rayleigh}}(98\%, 50\%) = 10 \log_{10}\!\left(\frac{\ln(1 - 0.98)}{\ln(1 - 0.50)}\right) = 7.516\text{ dB}
$$

Digital spectral-gating noise reducers crush the 50th-percentile bin while stranding isolated musical-noise tonelets at the 98th percentile, driving the 80th-percentile broadband $P_{98} - P_{50}$ spread above `15–40 dB`. When triggered, SpectraCraft disables harmonic subtraction and switches to **Time-Domain Heterodyned Phase-Coherent Modal Inpainting** (extracting each surviving partial's smooth heterodyned complex phasor via amplitude-squared weighted local phase locking and conservatively restoring eroded passive decay energy at shrinkage $\beta = 0.48$).

| Condition (`120` Trials Each) | Subtractive Cleaner: Improved / Worsened / Untouched | Subtractive Mean Out SNR | Rayleigh Dual Causal Inpainter: Improved / Worsened / Untouched | Dual Causal Mean Out SNR |
| :--- | ---: | ---: | ---: | ---: |
| Clean untouched (`54.00 dB` in) | 0 / 49 / 71 | 52.11 dB | **0 / 0 / 120** | **54.00 dB** |
| Digital NR spectral-gate damage (`25.15 dB` in) | 0 / 65 / 55 | 20.32 dB | **103 / 17 / 0** | **25.37 dB** |
| Additive off-manifold whistle (`16.76 dB` in) | 4 / 53 / 63 | 16.80 dB | **2 / 0 / 118** | **16.78 dB** |
| *Negative Control*: Severe NR anchor-wiped (`10.35 dB` in) | 1 / 1 / 118 | 10.35 dB | **5 / 0 / 115** | **10.35 dB** |

**Key Engineering Takeaway**: Subtractive cleanup worsened **`65 / 65` (`100%`)** of modified NR-damaged signals (`-4.83 dB` SNR loss), whereas the Rayleigh-gated heterodyned modal inpainter **improved `103 / 120` (`85.8%`)** while modifying **`0 / 120`** clean recordings and safely abstaining (`0` worsened) when extreme NR wiped out anchor observability. *(Note: Conservative ridge thresholds left most short whistles untouched to enforce `0` clean false modifications; tuning ridge persistence on real corpus WAVs is the next calibration step.)*

### Discovery 3: Solving Intra-Note Expression & Discovering the Convex-Hull Viscoelastic Blow-Up Law (`360` Trials)

Tracking continuous pitch bends $f_0(t)$ across body/pickup resonances $H_{\text{body}}(m f_0(t))$, dynamic palm/finger viscoelastic damping $(\sigma_0(t), \sigma_1(t))$, and mid-note re-pick power impulses from surviving anchor harmonics solved intra-note expression reconstruction—**and exposed a catastrophic extrapolation singularity when upper anchor harmonics are absent**:

| Missing-Harmonic Regime (`120` Trials Each) | Static Decay Error | Study 5 Onset-Only Error | Ungated Expression Tracker Error | Convex-Hull Gated Tracker Error | Gated Wins vs. Onset-Only |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Interpolation (`4 / 16` missing, inside hull) | 17.26 dB | 13.07 dB | 3.90 dB | **4.03 dB** | **120 / 120** |
| Heavy band loss (`10 / 16` missing, 6 anchors) | 20.87 dB | 13.38 dB | 4.86 dB | **4.62 dB** | **120 / 120** |
| *Negative Control*: Extrapolation (`14 / 16` missing; only $m=1,2$ survive + fret slap) | 19.19 dB | 18.26 dB | **117.34 dB (BLOW-UP)** | **15.77 dB** | **92 / 120** |

**Mathematical Proof of the Blow-Up & Convex-Hull Fix**: Because viscoelastic damping scales as $\Delta\alpha_m(t) = \Delta\sigma_0(t) + \Delta\sigma_1(t)\,m^{1.65}$, estimating $\Delta\sigma_1(t)$ from low anchors $m \in \{1, \dots, m_{\max,\mathcal{O}}\}$ and extrapolating to $m > m_{\max,\mathcal{O}}$ amplifies estimation noise by leverage $L(m) = (m / m_{\max,\mathcal{O}})^{1.65}$ (for $m=16, m_{\max,\mathcal{O}}=2$, $L(16) = 8^{1.65} \approx 30.9\times$ per step, accumulating `117.34 dB` divergence!). Applying the **Convex-Hull Leverage Shrinkage Gate**:

$$
\gamma_{\text{hull}}(m) = \begin{cases} 1, & m \le m_{\max,\mathcal{O}} \\ \dfrac{1}{1 + \left((m / m_{\max,\mathcal{O}})^{1.65} - 1\right)^2}, & m > m_{\max,\mathcal{O}} \end{cases}
$$

$$
\hat{\alpha}_m(t) = \gamma_{\text{hull}}(m)\left(\hat{\sigma}_0(t) + \hat{\sigma}_1(t) m^{1.65}\right) + \left(1 - \gamma_{\text{hull}}(m)\right)\alpha_{m,\text{prior}}
$$

preserves the **`13.07 dB -> 4.03 dB` (`120/120`)** intra-note expression breakthrough inside the hull while completely eliminating extrapolation blow-up outside the hull (`117.34 dB -> 15.77 dB`).

### Discovery 4: Four-Ontology Zero-Recording Hybrid Instrument & Thermodynamic Passivity Limits (`280` Trials + `44.1 kHz` WAV)

We implemented and rendered a zero-recording playable hybrid physical model (`SpectraCraft_CelloGlassPianoVoice_Hybrid.wav`) uniting:

1. **Piano Nonlinear Felt-Hammer Excitation** ($F_h = K_h (\Delta y)_+^{2.5}(1 + \tau_{\text{felt}}\Delta\dot{y}/\Delta y)_+$)
2. **Cello 19-Mode Stiff Dispersive String** (with continuous bow micro-sustain, portamento glide, and `5.3 Hz` vibrato)
3. **Coupled 12-Mode Chladni/Rayleigh Glass Shell** (coupled across a passive spring-dashpot bridge via the $O(M_A + M_B)$ Sherman–Morrison Trapezoidal solver)
4. **Continuous Human Vocal-Tract Formant Filter** (real-time `/a/ -> /i/ -> /u/` 3-formant resonator morph)

| Benchmark | Trials | Result | Scientific Implication |
| :--- | ---: | ---: | :--- |
| Explicit Forward Euler stability under high coupling | 120 | **120 / 120 blew up** | Naive time-stepping is unusable for stiff coupled instruments |
| Sherman–Morrison Trapezoidal $O(M_A+M_B)$ solver | 120 | **0 / 120 blow-ups** (`0.0` energy excess) | Unconditionally passive real-time DSP ready for Rust port |
| Coupled-energy passivity audit on true glass resonance | 80 | **80 / 80 preserved** | Energy sloshing between string and glass never violates $\dot{\mathcal{E}}_{\text{tot}} \le 0$ |
| Coupled-energy audit on delayed exogenous shimmer | 80 | **39 / 80 caught (`0` FA)** | Mid-note exogenous shimmer adding total energy is provably artificial |
| *Negative Control*: Onset-locked passive exponential fake shimmer | 80 | **0 / 80 caught (`80/80` ambiguous)** | Any artifact starting at $t=0$ that decays monotonically obeys passivity—proving ontology priors remain mandatory |

## 3. Three New Constitutional Laws Imprinted Into SpectraCraft Development

Add Laws 8, 9, and 10 directly alongside Laws 1–7 in `01_SPECTRACRAFT_BIBLE.md` during Google AI Studio implementation:

* **Law 8 (Complex Phasor Recurrence Over Decibel Curvature)**: Never evaluate periodic defect sharpness in decibel space ($20\log_{10}|Z|$), where legitimate two-mode sympathetic beating creates $-\infty$ logarithmic cusps. Always evaluate AR($p$) complex linear prediction residuals ($p \in \{2, 3\}$) and non-nodal phase jumps on instantaneous-$f_0$-demodulated complex phasors $Z_m[n] \in \mathbb{C}$.
* **Law 9 (Rayleigh `7.52 dB` Quantile Gate & Time-Domain Heterodyned Modal Inpainting)**: Before running any anomaly cleaner, measure the 80th-percentile off-manifold bin quantile spread $P_{98} - P_{50}$. When $P_{98} - P_{50} > 15\text{ dB}$ signals spectral-gating erosion, disable harmonic subtraction and apply conservative ($\beta \le 0.50$) time-domain heterodyned modal inpainting locked to amplitude-weighted surviving carrier phase.
* **Law 10 (Harmonic Convex-Hull Leverage Gate for Intra-Note Expression)**: Continuous intra-note expression tracking $(\hat{f}_0(t), \hat{\sigma}_0(t), \hat{\sigma}_1(t), \hat{F}_{\text{repick}}(t))$ must weight dynamic viscoelastic updates by the Convex-Hull Leverage Gate $\gamma_{\text{hull}}(m)$ whenever target mode $m$ exceeds the highest surviving anchor harmonic $m_{\max,\mathcal{O}}$.