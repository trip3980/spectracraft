# SpectraCraft Study 7: Multi-Note Body Tomography, Step S6 Room Survival, Polyphonic Ring-Over & AI Phase-Smear Laws (Laws 11–14)

**Document ID**: `05_SPECTRACRAFT_STUDY7_MULTINOTE_ROOM_POLYPHONY_AND_AI_SMEAR.md`\
**Status**: Executed Independent Python Simulation Benchmarks (`360` 12-note melodies \[`4,320` notes\] + `1,320` room, polyphonic, overdrive, and neural-artifact trials; real studio corpus & human listening validation remain open)\
**Companion Code & Audio**: `spectracraft_study7_lab.py`, `SpectraCraft_StepS6_Room_Vs_PostMic_Dropout_Demo.wav`

## 1. Scientific Scope of Study 7

Studies 1–6 operated on isolated, clean, anechoic single notes. Study 7 tested four real-world physical frontiers required for production evolution and Google AI Studio development:

1. **Whole-Performance Sympathetic Body Tomography**: Can examining a 12-note melodic phrase crack Study 6's `0/80` single-note `One Sound, Two Causes` blind spot *without* requiring the user to specify the instrument ontology—and even distinguish a true two-way mechanically coupled body from a one-way post-recording resonant EQ filter?
2. **Step S6 Room-Miked Survival (`CSB-S6-ROOM-MIKED-TEMPLATE`)**: Do room reflections destroy anechoic phase-recurrence detectors during vibrato, and can a thermodynamic $RT_{60}$ slope law separate post-mic digital dropouts from room acoustics?
3. **Polyphonic Ring-Over & Chord Collisions**: Can SpectraCraft untangle $3:2$ fifth and $2:1$ octave harmonic collisions when a loud open bass string rings over a melody note, and where does simultaneous chord strumming hit a mathematical wall?
4. **Intentional Tube Overdrive, Pick Grit & Modulation Pedals vs. AI Neural Phase-Smear**: Can cross-harmonic waveshaper phase invariants protect real electric-guitar grit and pedals while catching modern neural vocoder/diffusion phase-smear?

## 2. Quantitative Findings & Discovered Negative Controls

### Experiment 1: Cracking `One Sound, Two Causes` via Whole-Performance Sympathetic Body Tomography (`360` 12-Note Performances = `4,320` Notes)

Across $K = 12$ notes at varying fundamentals $\{f_{0,k}\}_{k=1}^{12}$, a real physical secondary resonator has fixed world-frame eigenfrequencies $\{\Omega_b\}_{b=1}^B$ whose excited energy on note $k$ obeys the **Lorentzian Mechanical Admittance Law**:

$$
E_{\text{body},b}(k) \propto \sum_{m=1}^{M} E_{\text{string},m}(k) \frac{\Gamma_b^2}{\left(m f_{0,k} - \Omega_b\right)^2 + \Gamma_b^2}
$$

Furthermore, a **true two-way mechanically coupled body** draws energy out of the primary string whenever $m f_{0,k} \approx \Omega_b$, creating measurable **sympathetic radiation damping load** ($\Delta\alpha_{k,m} > 0$) on the resonant string harmonic, whereas a **one-way post-recording static resonant EQ filter** satisfies Lorentzian gain *without* accelerating the string's own decay rate:

| Performance Condition (`90` 12-Note Phrases Each) | Study 6 Single-Note Passivity Caught | Tomography: Clean | Tomography: Consistent Physical Resonator | Tomography: Artificial Shimmer Caught | Level-2: Two-Way Mechanical Bridge Coupling Confirmed |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Clean dry instrument | 0 / 90 | **90 / 90** | 0 / 90 | 0 / 90 | 0 / 90 |
| Unlabeled true coupled-body hybrid | 0 / 90 | 0 / 90 | **90 / 90** | 0 / 90 | **90 / 90** |
| Onset-locked passive artificial shimmer (`0/80` single-note blind spot) | 0 / 90 | 0 / 90 | 0 / 90 | **90 / 90** | 0 / 90 |
| *Negative Control*: One-way post-recording static resonant EQ filter | 0 / 90 | 0 / 90 | **90 / 90** | 0 / 90 | **0 / 90** |

1. **Why Anechoic Phase Detectors Break in Reflective Rooms**: When a musician plays `55`-cent vibrato in a room, wall reflections delayed by `15–55 ms` superimpose past pitches $f_0(t - \tau_r)$ onto current pitch $f_0(t)$, driving Study 6's anechoic AR(3) complex-phasor detector from `0` false alarms to **`118 / 120` (`98.3%`) false alarms**.
2. **The Room $RT_{60}$ Thermodynamic Broadband Slope Bound**: Because diffuse energy inside a passive room of reverberation time $\widehat{RT}_{60}$ cannot decay faster than the acoustic bound $\kappa_{\text{room}} \frac{60}{\widehat{RT}_{60}}\text{ dB/s}$, post-microphone digital dropouts violate room thermodynamics regardless of vibrato:

| Room-Miked Condition (`120` Trials Each) | Study 6 Anechoic Phasor Detector Flagged | New Room $RT_{60}$ Thermodynamic Auditor Flagged | Engineering Meaning |
| :--- | ---: | ---: | :--- |
| Room-miked clean decay | 13 / 120 (FA) | **0 / 120** | Eliminates room-comb false alarms |
| Room-miked expressive vibrato | 118 / 120 (FA) | **3 / 120** | Survives reflection pitch-lag interference |
| Room-miked post-mic digital dropouts | 92 / 120 | **120 / 120** | Catches 100% of post-mic ADC/buffer/codec drops |
| *Negative Control*: Pre-amp cable dropouts *before* room | 114 / 120 | **4 / 120** | Pre-room dropouts echo naturally at $RT_{60}$, masking sharp drops |

3. **Important Negative Finding on Few-Note De-Rooming**: Single-note room-blind pluck error averaged **`6.40 mm`**, whereas naive 4-note room-response subtraction **worsened** pluck error to **`15.79 mm`** because averaging only $K=4$ notes leaks the calibration notes' own unknown $\sin(m\pi x_p/L)$ notches into the estimated room curve. **Never apply naive few-note spectral room subtraction without joint $(H_{\text{room}}, \{x_{p,k}\})$ optimization over $K \ge 12$ pitch-diverse notes.**

### Experiment 3: Polyphonic Ring-Over vs. Simultaneous Chord Collisions (`360` Two-String Trials, `+10 dB` Loud Bass String)

When a loud (`3.2x` amplitude) low string rings over a softer upper melody note at a $3:2$ fifth or $2:1$ octave:

* **Magnitude Power Subtraction** ($\sqrt{|Z_{\text{mix}}|^2 - |\hat{Z}_1|^2}$) **worsens** harmonic accuracy (`2.32 dB -> 6.69 dB`) because colliding harmonics interfere vectorially with cross-term $2\operatorname{Re}(Z_1 Z_2^\ast)$.
* **Persistent Complex-State Causal Subtraction** ($Z_{\text{mix}}(t) - \hat{Z}_1(t)$, propagating Note 1's pre-locked complex amplitude, decay $\hat{\alpha}_{1,m}$, and exact phase across Note 2's onset) reduces collided harmonic error to **`0.02 dB`**—**provided $\Delta t_{\text{onset}} > 0$ gives a clean pre-ring lock window**:

| Polyphonic Interval & Timing (`120` Trials Each) | Naive Monophonic Error (dB / mm) | Magnitude Power Subtraction (dB / mm) | Persistent Complex-State Subtraction (dB / mm) |
| :--- | ---: | ---: | ---: |
| Staggered `3:2` Fifth (`180 ms` ring-over) | 1.59 dB / 0.46 mm | 4.22 dB / 0.46 mm | **0.02 dB / 0.42 mm** |
| Staggered `2:1` Octave (`180 ms` ring-over) | 2.32 dB / 2.00 mm | 6.69 dB / 1.36 mm | **0.02 dB / 0.43 mm** |
| *Negative Control*: Simultaneous `2:1` Octave (`0 ms` chord strum) | **2.81 dB / 5.13 mm** | 13.24 dB / 21.39 mm | **13.24 dB / 21.39 mm (COLLAPSE)** |

### Experiment 4: Protecting Intentional Guitar Grit & Pedals While Catching AI Neural Phase-Smear (`480` Trials)

Any memoryless nonlinear tube/pedal overdrive $y(t) = \Psi\!\left(\sum_m A_m(t)\cos(m\phi_0(t) + \theta_m)\right)$ preserves deterministic cross-harmonic phase locking to the fundamental carrier phase $\phi_0(t)$. Crucially, cross-harmonic phase must be measured via **window-centered continuous-frequency DTFT phasors** ($t_{\text{rel}} \in [-W/2f_s, +W/2f_s]$ at exact $\hat{f}_1(n)$ and $m\hat{f}_1(n)$—never rounded integer FFT bins, which introduce $\pi$-scale frame-to-frame rounding jumps!):

$$
Z_m^{\text{cent}}(n) = \sum_{j=0}^{W-1} w[j] \, x[nH + j] \, e^{-i 2\pi m \hat{f}_1(n) \frac{j - W/2}{f_s}}, \qquad u_{\text{rel},m}(n) = \frac{Z_m^{\text{cent}}(n)}{\left|Z_m^{\text{cent}}(n)\right|} \left(\frac{\overline{Z_1^{\text{cent}}(n)}}{\left|Z_1^{\text{cent}}(n)\right|}\right)^{m}
$$

Taking the second circular difference $d_{2,m}(n) = \left(u_{\text{rel},m}(n)\overline{u_{\text{rel},m}(n-1)}\right)\overline{\left(u_{\text{rel},m}(n-1)\overline{u_{\text{rel},m}(n-2)}\right)}$ outside the causal `[0, 45 ms]` pick-scrape attack window cancels both static waveshaper phase offsets and slow (`0.5–2 Hz`) analog chorus/phaser LFO sweeps, isolating high-rate (`>15 Hz`) stochastic neural vocoder/diffusion phase dispersion:

| Guitar / Artifact Condition (`120` Trials Each) | Naive Clean-Physics Spectral Detector Flagged | Window-Centered Waveshaper Phase-Lock & Onset Auditor Flagged |
| :--- | ---: | ---: |
| Clean guitar + `25 ms` pick-scrape grit | 100 / 120 (FA) | **0 / 120** |
| Intentional tube overdrive + pick-scrape grit | 120 / 120 (FA) | **0 / 120** |
| *Negative Control*: Analog `1.1 Hz` chorus/phaser pedal | 0 / 120 | **0 / 120** |
| **AI neural vocoder / diffusion phase-smear & swirl** | 3 / 120 (Missed 117!) | **120 / 120** |

## 3. Constitutional Laws 11–14 for Google AI Studio Implementation

Append Laws 11–14 directly to `01_SPECTRACRAFT_BIBLE.md` and enforce them across Track B and Step S6 qualification:

* **Law 11 (Whole-Performance Lorentzian Tomography & Two-Way Bridge Drawdown)**: Whenever multi-note context ($K \ge 8$ pitch-diverse notes) is available, infer unknown coupled instrument body modes automatically via world-frequency clustering + Lorentzian admittance correlation ($R \ge 0.78$), and test primary-mode sympathetic decay loading ($\Delta\alpha_{k,m} > 0$ at $m f_{0,k} \approx \Omega_b$) to distinguish true two-way mechanical bodies from one-way post-recording EQ filters.
* **Law 12 (Step S6 Room-Miked Thermodynamic Gate & Few-Note De-Rooming Prohibition)**: Never run anechoic single-harmonic phase-jump thresholds unadjusted on room-miked vibrato (`98.3%` false-alarm rate). Detect post-mic digital dropouts via the broadband $\widehat{RT}_{60}$ thermodynamic decay bound, and prohibit naive $K < 12$ spectral room subtraction so calibration pluck notches never contaminate room estimates.
* **Law 13 (Complex-Only Staggered Ring-Over Subtraction; Simultaneous-Chord Abstention)**: Never apply magnitude power subtraction (`|Z_mix|^2 - |Z_1|^2`) to colliding polyphonic harmonics. Apply persistent complex-state subtraction ($Z_{\text{mix}} - \hat{Z}_1$) **only** when pre-onset lead time $\Delta t \ge 60\text{ ms}$ locks Note 1's phase and decay; abstain on simultaneous $\Delta t \approx 0$ octave/fifth chord strums.
* **Law 14 (Window-Centered Continuous-Frequency Cross-Harmonic Phase Locking)**: Protect pick-scrape transients inside `[0, 45 ms]` of verified note onsets and evaluate cross-harmonic phase roughness $1 - \operatorname{Re}\overline{d_{2,m}}$ strictly using window-centered continuous-frequency DTFT phasors so tube overdrive (`0/120` FA) and LFO modulation pedals (`0/120` FA) are preserved while stochastic AI neural phase-smear (`120/120`) is isolated.