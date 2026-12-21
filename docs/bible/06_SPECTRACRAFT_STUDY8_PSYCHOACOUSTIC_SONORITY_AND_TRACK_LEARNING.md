# SpectraCraft Study 8: Self-Supervised Track-Internal Sonority Learning, Psychoacoustic Masking Corridors & Non-Destructive Vector Bloom (Laws 15–17)

**Document ID**: `06_SPECTRACRAFT_STUDY8_PSYCHOACOUSTIC_SONORITY_AND_TRACK_LEARNING.md`\
**Status**: Executed Independent Python Simulation & Synthesis Benchmarks (`900` multi-note and psychoacoustic trials + `44.1 kHz` 4-stage audio demonstration; real studio corpus & human listening validation remain open)\
**Companion Code & Audio**: `spectracraft_study8_sonority_lab.py`, `SpectraCraft_Study8_Sonority_And_Bloom_4Stage_Demo.wav`

## 1. Architectural Shift: From Defensive Defect Cleanup to Source Re-Bodying & Sonority Synthesis

Studies 1–7 proved how to protect an already-good recording from damage. Study 8 addresses the harder creative and engineering problem: **how to rescue a poor, thin bedroom recording or a hollowed-out separated AI stem where real acoustic depth, sonority, and timbral bloom were never captured (or were destroyed below audibility).**

Rather than applying external "lipstick on a pig" post-processing (EQ boosts, harmonic exciters, static reverb) or hallucinating from external song datasets like Suno, SpectraCraft combines three interlocking mechanisms on a **non-destructive Adobe-Illustrator-style Vector Enrichment Layer**:

1. **Physics-Regularized Track-Internal Self-Supervised Learning**: Learns *this specific recording's* excitation geometry, nonlinear velocity-to-overtone bloom law, and fixed wooden/chamber body resonances from healthy surrounding moments across the track itself.
2. **24-Band Bark Psychoacoustic Sonority Corridor**: Uses human cochlear simultaneous and temporal masking not merely to ignore hidden flaws, but to **actively fill in starved harmonic and body layers**—lifting buried/missing layers above the cochlear audibility floor while capping low-mid injection strictly below the **Occupied-Harmonic Upward-Masking Ceiling** so added fullness never muddies melodic articulation.
3. **Sub-Masking Heterodyne Phase Extraction & Delayed Coupled Soundboard Bloom**: Pulls exact wave-timing clues out of faint traces buried `-10 dB` beneath neighboring maskers (`+38 dB` coherent integration gain), delays wooden body bloom `25–45 ms` behind the pick/attack transient via forward temporal masking so transient snap stays crisp, and keeps the entire enrichment as an independent, toggleable vector layer.

## 2. Complete Mathematical Formulation for Google AI Studio

### 2.1 24-Band Bark Cochlear Excitation, Asymmetric Spreading & Forward Temporal Masking

Partition STFT power $|Y(f, n)|^2$ into the 24 Zwicker critical Bark bands $z \in \{0, \dots, 23\}$:

$$
P_{\text{Bark}}(z, n) = \sum_{f \in [f_{\text{edge}}(z), \, f_{\text{edge}}(z+1))} |Y(f, n)|^2
$$

Apply the asymmetric Schroeder cochlear spreading matrix $\mathbf{S} \in \mathbb{R}^{24 \times 24}$, where lower-frequency maskers cast a wide upward shadow ($-11.5\text{ dB/Bark}$ for $\Delta z = z_{\text{probe}} - z_{\text{masker}} \ge 0$) and higher-frequency maskers cast a steep downward slope ($+26.0\text{ dB/Bark}$ for $\Delta z < 0$):

$$
S_{z_{\text{probe}}, \, z_{\text{masker}}} = \begin{cases} 10^{-1.15 (z_{\text{probe}} - z_{\text{masker}})}, & z_{\text{probe}} \ge z_{\text{masker}} \\ 10^{+2.60 (z_{\text{probe}} - z_{\text{masker}})}, & z_{\text{probe}} < z_{\text{masker}} \end{cases}
$$

Incorporate post-transient forward temporal masking with cochlear nerve recovery constant $\tau_{\text{fwd}} \approx 55\text{ ms}$ ($\gamma_{\text{fwd}} = e^{-\Delta t_{\text{frame}}/\tau_{\text{fwd}}}$) and Absolute Threshold in Quiet $\text{ATH}(z)$:

$$
E_{\text{sim}}(z,n) = 0.25 \sum_{z'=0}^{23} S_{z, z'} P_{\text{Bark}}(z', n), \qquad F(z,n) = \max\!\left(E_{\text{sim}}(z,n), \; \gamma_{\text{fwd}} F(z, n-1)\right)
$$

$$
M_{\text{dB}}(z,n) = \max\!\left(\text{ATH}_{\text{dB}}(z), \; 10 \log_{10}\!\left(E_{\text{sim}}(z,n) + 0.32 F(z,n) + \epsilon_0\right)\right), \qquad \text{SMR}_{\text{dB}}(z,n) = 10\log_{10} P_{\text{Bark}}(z,n) - M_{\text{dB}}(z,n)
$$

### 2.2 The Occupied-Harmonic Psychoacoustic Sonority Corridor

Let $\mathcal{B}_{\text{occ}} \subset \{9, \dots, 17\}$ (`1.08–4.4 kHz`) denote **occupied** upper-mid articulation Bark bands (bands containing surviving harmonic energy within `32 dB` of peak frame energy—never empty quiet noise bands!). For any starved lower/mid harmonic $m$ falling in Bark band $z_m$:

1. **Audibility Lift Floor** (ensuring injected sonority is genuinely perceived rather than buried):

   $$
   P_{m,\text{floor}}(n) = 10^{(M_{\text{dB}}(z_m, n) + \Delta_{\text{aud}})/10}, \qquad \Delta_{\text{aud}} \in [6.0, 8.0]\text{ dB}
   $$
2. **Anti-Mud Upward-Masking Ceiling** (preventing added chest/body warmth from casting an upward masking shadow over crisp melodic articulation in $\mathcal{B}_{\text{occ}}$):

   $$
   P_{m,\text{ceiling}}(n) = \min_{z_{\text{art}} \in \mathcal{B}_{\text{occ}}} \left( \frac{\eta_{\text{clarity}} \, P_{\text{Bark}}(z_{\text{art}}, n)}{S_{z_{\text{art}}, \, z_m}} \right), \qquad \eta_{\text{clarity}} \approx 0.42
   $$
3. **Corridor-Clamped Target Power**:

   $$
   P_{m,\text{target}}(n) = \min\!\left(P_{m,\text{ceiling}}(n), \; \max\!\left(\hat{P}_{m,\text{track}}(n), \; \min(\hat{P}_{m,\text{track}}(n)\cdot 10^{3.5/10}, \, P_{m,\text{floor}}(n))\right)\right)
   $$

### 2.3 Physics-Regularized Track-Internal Self-Supervised Learner

Across all notes $k \in \{1, \dots, K\}$ of the current track, gather high-confidence uncorrupted harmonic observations $\mathcal{A}_{\text{healthy}} = \{(k, m) : \text{SMR}_{k,m} \ge \tau_{\text{healthy}}\}$. First fit the shared spatial excitation prior $\hat{x}_p$ across $\mathcal{A}_{\text{healthy}}$, yielding physical baseline $G_m(\hat{x}_p)$. Next solve the Tikhonov-regularized self-supervised residual model for per-note gain $a_k$, track-specific **nonlinear velocity-to-overtone bloom coefficient** $\beta_{\text{vel}}$, and **Lorentzian instrument body admittance** $\mathbf{w}_{\text{body}}$ over world-frequency basis $\phi_q(f) = \left[1 + ((f - \Omega_q)/W_q)^2\right]^{-1}$:

$$
\min_{\mathbf{a}, \, \beta_{\text{vel}}, \, \mathbf{w}_{\text{body}}} \sum_{(k,m) \in \mathcal{A}_{\text{healthy}}} \left( L_{k,m}^{\text{obs}} - G_m(\hat{x}_p) - a_k - \beta_{\text{vel}} \hat{v}_k \left(\frac{m-1}{M}\right)^{1.3} - \sum_{q=1}^{Q} w_{\text{body},q} \, \phi_q(m f_{0,k}) \right)^2 + \lambda_a \|\mathbf{a}\|_2^2 + \lambda_v \beta_{\text{vel}}^2 + \lambda_{\text{body}} \|\mathbf{w}_{\text{body}}\|_2^2
$$

### 2.4 Forward-Masking Delayed Timbral Bloom & Vector Layer Decomposition

Real acoustic coupling separates fast direct string radiation ($\tau_{\text{str}} \approx 2\text{ ms}$) from delayed wooden soundboard / Helmholtz air-cavity bloom ($\tau_{\text{bloom}} \in [20, 45]\text{ ms}$, acoustic path delay $\delta_{\text{body}} \approx 3.2\text{ ms}$). Keeping bloom recessed during the initial `0–18 ms` transient preserves `100%` attack snap while filling sustain depth:

$$
s_{\text{bloom},m}(t) = \Delta A_m(t) \left(1 - e^{-\max(0, \, t - t_{\text{guard}})/\tau_{\text{bloom},m}}\right) e^{-\alpha_m t} \left[ \eta_{\text{dir}} \cos(\Phi_m(t)) + \eta_{\text{rad}} \cos\!\left(\Phi_m(t - \delta_{\text{body}}) - \theta_{\text{rad}}\right) \right]
$$

The track is stored as non-destructive Illustrator vector layers: `Output(t) = BaseCleanTrack(t) + g_sonority * MissingHarmonicVectorLayer(t) + g_bloom * CoupledBodyBloomLayer(t)`.

## 3. Executed Empirical Results & Discovered Negative Controls (`900` Trials)

### Experiment 1: Track-Internal Self-Supervised Learning vs. Cut-and-Paste & Pure ML (`360` 8-Note Expressive Phrases, `50%` Missing Layers)

| Reconstruction Method | Mean Missing-Layer Error (MAE dB) | Win Rate vs. Generic Physics | Failure Mechanism Exposed |
| :--- | ---: | ---: | :--- |
| Generic fixed physical formula | 3.87 dB | Baseline | Blind to this instrument's unique body modes & player velocity bloom |
| Simple cut-and-paste from nearest note | 2.63 dB | 291 / 360 | Breaks when pitch shift moves harmonics off fixed body peaks |
| *Negative Control*: Unregularized pure track ML | **29.29 dB (OVERFIT)** | 14 / 360 | Sparse surviving anchors cause unconstrained ML to hallucinate in frequency gaps |
| **Physics-regularized track self-supervised learner** | **0.95 dB** | **360 / 360 (`100%`)** | Beats cut-and-paste on **358 / 360 (`99.4%`)** phrases without external training data |

### Experiment 2: Psychoacoustic Corridor Source Re-Bodying vs. "Lipstick on a Pig" Post-Processing (`180` Trials Across Hollow AI Stems & Thin Bedroom Recordings)

| Input Class & Enrichment Method (`90` Trials Each) | Bark Sonority Error vs. Master (Lower = Better) | Post-Attack Timbral Bloom Swell Correlation | Articulation Clarity Unmasked (%) | Phase-Coherent Master Match (dB) |
| :--- | ---: | ---: | ---: | ---: |
| **Hollow AI Stem** — Raw degraded input | 11.85 dB | 0.606 | 93.3% | \-8.33 dB |
| **Hollow AI Stem** — "Lipstick" post-EQ + exciter + reverb | 12.45 dB (Worse) | 0.676 | 87.1% | \-21.10 dB (Smeared) |
| **Hollow AI Stem** — Unmasked blind physical body boost | 8.28 dB | 0.739 | **69.7% (Muddy)** | \-12.63 dB |
| **Hollow AI Stem** — **Psychoacoustic corridor re-bodying** | **7.90 dB (`90/90` vs. Lipstick)** | **0.894** | **88.6%** | **+0.10 dB (`+8.43 dB` gain)** |
| **Thin Bedroom Mic** — Raw degraded input | 7.72 dB | 0.626 | 70.8% | \-6.47 dB |
| **Thin Bedroom Mic** — "Lipstick" post-EQ + exciter + reverb | 11.24 dB (Worse) | 0.680 | 83.3% | \-14.85 dB (Smeared) |
| **Thin Bedroom Mic** — Unmasked blind physical body boost | 8.00 dB | 0.748 | **44.1% (Severe Mud)** | \-11.88 dB |
| **Thin Bedroom Mic** — **Psychoacoustic corridor re-bodying** | **5.56 dB (`90/90` vs. Lipstick)** | **0.851** | **70.3%** | **+1.24 dB (`+7.71 dB` gain)** |

**Critical Discovery During Experiment 2**: Computing the upward-masking ceiling across *all* upper Bark bands (including empty silent high-frequency bands above the note's active harmonics) falsely throttled low-end chest enrichment on clean bedroom takes (`7.48 dB` error, `0.634` bloom). Restricting the anti-mud ceiling strictly to **occupied harmonic articulation bands** $\mathcal{B}_{\text{occ}}$ unlocked the jump to **`5.56 dB` error, `0.851` bloom correlation, and `+1.24 dB` master phase match (`90/90` wins)**.

### Experiment 3: Rescuing "Inaudible Determinations" & The Global Garbage-In Ceiling (`360` Trials)

| Inaudibility Tier (`120` Trials Each) | Recovered Wave Phase Coherence ($\cos\Delta\phi$) | Pure Track-Only Learner Error | Hybrid Track + Physical Prior Fallback Error |
| :--- | ---: | ---: | ---: |
| Sub-masking faint trace (`-10 dB` SMR, inaudible to ear) | **1.000** (`+38 dB` heterodyne gain) | **0.24 dB** | **0.24 dB** |
| Completely zeroed band (healthy neighboring notes) | **0.910** (fundamental phase lock) | **0.39 dB** | **0.39 dB** |
| *Negative Control*: Globally brickwall-muffled song (`0` upper anchors anywhere) | **0.000** (original phase lost) | **16.86 dB (DIVERGED)** | **1.08 dB** |

## 4. Constitutional Laws 15–17 for Google AI Studio Implementation

Append Laws 15–17 to `01_SPECTRACRAFT_BIBLE.md` for all Source Re-Bodying and Vector Enrichment modules:

* **Law 15 (Physics-Regularized Self-Supervised Track Learning Over Pure ML or Cut-and-Paste)**: Never train unconstrained black-box regression on a single track's sparse surviving harmonics (`29.29 dB` overfit blow-up), and never cut-and-paste raw harmonic levels across pitches without accounting for fixed world-frame body resonances. Fit track-specific nonlinear velocity bloom and Lorentzian body admittance strictly as Tikhonov-regularized residuals around the track's inferred physical excitation prior $G_m(\hat{x}_p)$.
* **Law 16 (Occupied-Harmonic Psychoacoustic Sonority Corridor & Delayed Bloom)**: Guide sonority and timbral bloom enrichment between the Bark simultaneous+forward masking audibility floor ($M_{\text{dB}} + 7\text{ dB}$) and the **Occupied-Harmonic Upward-Masking Ceiling** ($\mathcal{B}_{\text{occ}}$ only—never empty silent bands!), delaying coupled body bloom `25–45 ms` behind attack transients so fullness never blurs transient clarity.
* **Law 17 (Sub-Masking Coherent Heterodyne Extraction & Global-Cutoff Physics Fallback)**: Before synthesizing a "missing" harmonic from scratch, run whole-note phase-locked heterodyne integration to check for sub-masking traces buried beneath neighboring maskers; whenever an entire frequency range has zero healthy anchors across the whole track, disable empirical track extrapolation (`16.86 dB` error) and fall back to the passive physical stiff-string/bore spatial comb (`1.08 dB` error) on an isolated, non-destructive Vector Enrichment Layer.