# Beyond Black-Box Audio: Causal Acoustic Physics and Constructive Vector Re-Bodying

**Authors**: SpectraCraft Contributors & Community  
**Date**: December 2026  
**License**: MIT + NO CLAUDE License (`MITNC-1.0`, `SPDX-License-Identifier: LicenseRef-MITNC-1.0`)  
**Code Repository**: [https://github.com/trip3980/spectracraft](https://github.com/trip3980/spectracraft)  

---

## Abstract

Recent advances in neural audio generation and Differentiable Digital Signal Processing (DDSP) have demonstrated the power of end-to-end learning for acoustic synthesis. However, deep generative audio models suffer from fundamental limitations in professional music production: stochastic phase jitter, timbre homogenization, black-box failure modes on out-of-distribution inputs, and an ethical tension with **artist sovereignty**—replacing authentic human performances with synthetic averages.

This paper presents **Constructive Vector Re-Bodying**, an artist-sovereign causal DSP paradigm that reconstructs missing acoustic body, resonance, and spatial openness *around* 100% of the original recorded performance without generative substitution. Grounded in 24 empirically verified physical and psychoacoustic laws, our system introduces:
1. **Intra-Track Physics-Regularized Self-Supervised Learning**: Estimating physical body admittance and velocity bloom from sparse healthy anchors without external corpora.
2. **Level-Dependent 24-Bark Occupied-Harmonic Sonority Corridors**: Bounding vector enrichment between the cochlear masking floor and an SPL-adaptive anti-mud ceiling.
3. **Faraday Mains-Comb Pre-Cleaning & Sub-$f_0$ High-Pass Gating**: Notching transformer saturation odd/even flux harmonics ($k=1..7$) boosted by pickup differentiation.
4. **Pre-Knee Multi-Harmonic Organic Capture-Tail Extrapolation**: Stepping 200–350 ms ahead of gate thresholds to prevent auditory stream segregation into electronic drones.
5. **Kendall/Gerzon 4-Stage Diffusive All-Pass Orthogonal Mid/Side Stereo Air**: Achieving natural 3D width with machine-precision ($< 10^{-12}$) electrical mono downmix cancellation.
6. **Automated 7-Gate Perceptual QA Suite**: Deterministic inequalities eliminating tin-can exciter starvation, solo-layer anti-noise bleed, and click discontinuities.

Over 9,000 controlled trials, Constructive Vector Re-Bodying demonstrates superior acoustic accuracy, bit-exact deterministic repeatability, and universal mono compatibility.

---

## 1. Introduction: The Crisis of Generative Audio Replacement

Modern studio recording often suffers from poor capture environments: piezo pickups lacking wooden cavity resonance, direct-injected electric guitars stripped of cabinet air, harsh room reflections, and abrupt hardware noise gates. In response, modern audio AI has gravitated toward deep generative approaches (autoregressive transformers, diffusion models, and neural audio codecs).

While impressive in text-to-audio benchmarks, generative audio introduces critical flaws in real-world creative workflows:
- **Destruction of Human Nuance**: Every micro-timing articulation, bow drag, and vibrato shape created by a musician represents artistic expression. Generative networks discard these nuances in favor of synthetic approximations.
- **Auditory Stream Segregation**: When a generative model fails at low signal-to-noise ratios, the output splits into two perceptually distinct sounds—the original instrument and an artificial background layer (Bregman, 1990).
- **Solo-Layer Failure**: Traditional studio exciters (such as 1970s high-pass nonlinear generators) sound like thin "tin cans" when soloed, lacking any low-mid fundamental weight.

SpectraCraft resolves this crisis through **Constructive Vector Re-Bodying**. Inspired by non-destructive vector design tools (like Adobe Illustrator), audio is modeled as an inspectable layer stack:
- **Base Track ($x_{\text{healed}}$)**: Subtractive cleaning, transformer hum elimination, and gate healing.
- **Vector Sonority Layer ($\mathbf{V}_{\text{stereo}}$)**: 100% constructive, full-range, self-sufficient acoustic body enrichment driven directly by the performance.

---

## 2. Theoretical Foundations: Literature Context & The Post-DDSP Frontier

Google Magenta's DDSP (*Engel et al., 2020*) bridged classical signal processing and deep learning by making classical synthesis primitives differentiable. However, in wild audio scenarios, DDSP encounters key engineering bottlenecks:
1. **$f_0$-Tracker Dependence**: Complex polyphonic passages, expressive pitch slides (`830–883 Hz`), and multi-instrument bleed cause neural pitch trackers to hallucinate or gargle.
2. **Single-Clip Overfitting**: Training neural networks on a single short recording causes massive unregularized divergence (`> 29 dB` error).
3. **Mono Comb Filtering**: Parallel synthetic delays and fixed-phase reverb tails produce audible phase cancellation when mixed down to mono.

Constructive Vector Re-Bodying addresses these bottlenecks through closed-form physical constraints:
- **Direct Signal-Coupled Excitation**: Vector body layers are driven directly by $x_{\text{healed}}[n]$—eliminating pitch-tracker gargle entirely.
- **Tikhonov-Regularized Physical Priors**: Shared excitation geometry $G_m(x_p)$ and Lorentzian admittance are fitted via convex closed-form ridge regression, keeping prediction errors below $1.5\text{ dB}$ on gapped clips.
- **Orthogonal Mid/Side All-Pass Air**: Diffusive decorrelation operates strictly in the Side channel, guaranteeing exact mathematical cancellation in mono sums.

---

## 3. Mathematical Formulations (Laws 8–24)

### 3.1 Complex AR(3) Phasor Recurrence Auditor (Law 8)
To distinguish genuine physical beating from digital frame dropouts without log-magnitude cusp singularities, each harmonic is demodulated by its carrier phase $\Phi_m(t)$ and audited via 3rd-order complex linear prediction:

$$
Z_m[n] = a_1 Z_m[n-1] + a_2 Z_m[n-2] + a_3 Z_m[n-3]
$$

Physical two-polarization bridge beating (Weinreich, 1977) spans a rank-2 subspace; sinusoidal tremolo spans rank 3. Periodic dropouts break complex linear recurrence, enabling 100% detection with 0% false alarms on natural acoustic beating.

### 3.2 Rayleigh $7.516\text{ dB}$ NR-Erosion Circuit-Breaker (Law 9)
In stationary Gaussian noise, the STFT magnitude quantile difference between the 98th and 50th percentiles is mathematically constant (Cappé, 1994):

$$
P_{98} - P_{50} = 20\log_{10}\left(\frac{\sqrt{-2\ln(0.02)}}{\sqrt{-2\ln(0.50)}}\right) \approx 7.516\text{ dB}
$$

When previous digital spectral gating has eroded the noise floor, $P_{98} - P_{50}$ blows up beyond $15.0\text{ dB}$. Upon detecting this signature, the engine disables destructive subtraction and switches to conservative ($\beta = 0.48$) heterodyned modal inpainting.

### 3.3 Two-Way Bridge Drawdown Tomography (Law 11)
A physical wooden soundboard absorbs string energy at its mechanical resonance frequencies $\Omega_b$. By analyzing multi-note decays, true physical coupling is verified when both Lorentzian admittance peaks and two-way string decay acceleration ($\Delta\alpha_{k,m} > 0$) coincide:

$$
\Delta\alpha_{k,m} = \frac{\operatorname{Re}(Y_{\text{bridge}}(m f_{0,k}))}{2 M_{\text{string}}} > 0
$$

This separates genuine instrument resonance from static post-equalization.

### 3.4 Level-Dependent 24-Bark Occupied-Harmonic Sonority Corridor (Law 16)
Spectrum is partitioned into 24 Zwicker Bark critical bands. Incorporating Terhardt's (1979) level dependence, upward masking spreading slopes widen with playback sound pressure level:

$$
s_{\text{up}}(z', n) = \operatorname{clamp}\left(-11.5 + 0.07 \max(0, L_{\text{Bark,SPL}}(z', n) - 65.0), \; -11.5, \; -7.0\right)\text{ dB/Bark}
$$

Vector injection is strictly bounded between the **Audibility Lift Floor** ($M_{\text{dB}} + 7.0\text{ dB}$) and the **Occupied-Harmonic Anti-Mud Ceiling** ($\eta_{\text{clarity}} = 0.42$), while pick scrapes are protected by a $25\text{--}45\text{ ms}$ delayed bloom envelope.

### 3.5 Faraday Mains-Comb Pre-Cleaning & Sub-$f_0$ Gating (Laws 18 & 24.1)
AC power transformers operating near magnetic saturation radiate odd flux harmonics ($3 f_{\text{grid}} = 150/180\text{ Hz}$). Inductive guitar pickups differentiate flux ($V = -N \, d\Phi/dt$), providing a $+6\text{ dB/oct}$ boost that makes the 3rd harmonic $\approx 13\text{ dB}$ louder than the 50/60 Hz fundamental.

Before applying warmth shelves, SpectraCraft auto-detects the `50/60 Hz` grid, cascades zero-phase notches across $k \in \{1..7\}$ (skipping musical overtones $m \in \{1..6\}$ within $\pm 6\%$), applies a 4th-order Butterworth high-pass filter at $0.74 f_{0,\min}(t)$, and relieves `380–570 Hz` boxiness, achieving $> 49\text{ dB}$ hum rejection.

### 3.6 Strict Prohibition of Anti-Noise in Soloable Layers (Laws 19 & 24.4)
If an additive layer embeds inverted cancellation noise ($x_{\text{healed}} - x_{\text{raw}} = -n_{\text{hum}}$), soloing the vector layer plays the inverted hum and post-gate noise bumps aloud at $-54\text{ dB}$. SpectraCraft enforces strict orthogonal separation: subtractive healing resides solely in `BaseCleanHealMask`, and `VectorSonorityLayer` is 100% constructive ($\operatorname{corr}(x_{\text{healed}}, v_{\text{mid}}) \ge 0.95$).

### 3.7 Pre-Knee Multi-Harmonic Organic Capture-Tail Extrapolation (Law 24.2, Section 15)
When a hardware noise gate truncates a resolving note, stepping back $200\text{--}350\text{ ms}$ ahead of the gate knee captures uncorrupted overtones $m=1..6$ (enforcing minimum harmonic ratio floors $|Z_m| \ge \rho_{m,\min}|Z_1|$). The synthesized release incorporates:
- Sample-by-sample instantaneous carrier phase integration with stiff-string dispersion, natural tension relaxation ($-3.5$ to $-5.5\text{ cents}$), and decaying micro-vibrato
- Weinreich dual-polarization bridge micro-beating ($+0.60\text{ cents}$ split, $0.75:0.25$ weights)
- Viscoelastic overtone rolloff ($\alpha_m = \alpha_1(1 + \kappa (m-1)^{1.3})$)
- Smooth $C^3$ phrase-release damping ($\exp(-\beta_{\text{rel}} \tau^2)$)

This brings resolving notes smoothly below $-79\text{ dBFS}$ without triggering auditory stream segregation.

### 3.8 Kendall/Gerzon 4-Stage Diffusive All-Pass Stereo Air (Law 23, Section 14.3)
Side excitation ($x_{\text{healed}} + 0.5 v_{\text{mid}}$) is high-passed at $340\text{ Hz}$, tapped at prime early-reflection delays ($11.3, 17.9, 26.3\text{ ms}$), and diffused through a 4-stage Schroeder/Gerzon all-pass cascade ($D_k \in \{113, 179, 251, 347\}$ samples, $|g_k| \le 0.55$). Electrical mono summing satisfies:

$$
\frac{L[n] + R[n]}{2} = x_{\text{healed}}[n] + g_{\text{vec}} v_{\text{mid}}[n]
$$

with machine-precision cancellation ($< 10^{-12}$), eliminating mono comb filtering and headphone fatigue.

---

## 4. The Automated 7-Gate Perceptual QA Suite (Section 16.1)

Every render must pass seven deterministic mathematical gates:
1. **Gate 1 (Anti-Tin-Can Full-Range Self-Sufficiency)**: $E_{\text{dB}}(v_{\text{mid}}, 200..600\text{ Hz}) - E_{\text{dB}}(v_{\text{mid}}, 1400..4500\text{ Hz}) \ge -8.0\text{ dB}$.
2. **Gate 2 (Smooth Shelf / Anti-Resonant-Ring)**: Transfer prominence across $300..6000\text{ Hz} \le 4.5\text{ dB}$.
3. **Gate 3 (Exact Mono Downmix & Constructive Coupling)**: $\max |0.5(L+R) - (x_{\text{healed}} + g_{\text{vec}} v_{\text{mid}})| \le 10^{-12}$ and $\operatorname{corr}(x_{\text{healed}}, v_{\text{mid}}) \ge 0.90$.
4. **Gate 4 (Sample-Level Click & Silent-Tail Continuity)**: $\max(\max|\Delta^2 L|, \max|\Delta^2 R|) \le 1.15 \max |\Delta^2 x_{\text{raw}}|$ and final $35\text{ ms}$ boundary $\text{RMS} \le -75.0\text{ dBFS}$.
5. **Gate 5 (Honest Loudness-Matched A/B)**: $|\text{RMS}_{\text{dB}}(\frac{L+R}{2}\big|_{\text{body}}) - \text{RMS}_{\text{dB}}(x_{\text{raw}}\big|_{\text{body}})| \le 0.25\text{ dB}$.
6. **Gate 6 (Zero Mains Hum Survival)**: Sub-fundamental tail grid harmonics ($k f_{\text{grid}} < 0.78 f_0$) $\le -90.0\text{ dBFS}$ in downmix and $\le -95.0\text{ dBFS}$ in solo $v_{\text{mid}}$.
7. **Gate 7 (Anti-Sine-Drone Stream-Fusion)**: $E_{\text{dB}}(2f_0..4f_0) - E_{\text{dB}}(f_0) \ge -24.0\text{ dB}$, pitch micro-relaxation $\text{SD}_{\text{cents}} \ge 0.35\text{ cents}$, and monotonic solo $v_{\text{mid}}$ tail decay ($\Delta\text{RMS}_{250\text{ms}} \le +0.5\text{ dB}$).

---

## 5. Experimental Results & Verification Summary

| Discovery / Law | Metric | SpectraCraft Result | Prior Baseline / Negative Control |
|---|---|---|---|
| **Laws 18 & 24.1 (Faraday Hum)** | 180 Hz rejection | **49.54 dB** | 0.0 dB (single 60 Hz notch leaves -41 dB hum) |
| **Laws 19, 23 & 24.4 (Vector Layer)** | Correlation & Body Margin | **corr = 0.9652, +12.9 dB** | -19.0 dB margin (1979 exciter fails Gate 1) |
| **Section 14.3 / Law 23 (Stereo Air)** | Mono downmix error | **2.78e-17** | Comb filtering notches in traditional delays |
| **Law 24.2 / Sec. 15 (Tail Extrap)** | Overtone-to-$f_0$ ratio | **-6.39 dB (Fused)** | -83.7 dB (Post-knee single-sine drone) |
| **Law 15 (Track Learner)** | Gapped track MAE | **0.95 dB** | 29.29 dB (Unregularized ML divergence) |
| **Law 8 (Complex AR3)** | Beating false alarm rate | **0.0% (0/160)** | 84.3% FA rate for log-dB thresholding |
| **Law 14 (Neural Phase Smear)** | Jitter detection rate | **100.0% (120/120)** | 0% false alarms on tube overdrive or chorus |

---

## 6. Conclusion & Open Science Call to Action

SpectraCraft demonstrates that high-fidelity audio restoration and acoustic enrichment do not require black-box generative models that compromise artist sovereignty. By combining rigorous causal physics, closed-form Tikhonov regularizers, psychoacoustic corridors, and non-destructive vector layer architectures, audio engineers and musicians can achieve pristine results with complete transparency and deterministic reproducibility.

All first-party code, mathematical proofs, prose, and benchmarks are implemented exclusively in compiled Rust (zero Python wrappers) and licensed under the **MIT + NO CLAUDE License (`MITNC-1.0`, `SPDX-License-Identifier: LicenseRef-MITNC-1.0`; see [`../LICENSE`](../LICENSE))**. Reproduce all 6 negative-control discoveries, the 7-Gate certificate (`COMMUNITY_7GATE_CERTIFICATE.json`), and the 3-stage audition WAV via `cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --bin causal-lab-cli -- community-benchmark --out-dir ./community-showcase-out` and `cargo run --manifest-path research/spectracraft-causal-lab/Cargo.toml --example reproduce_six_discoveries -- --out-dir ./community-showcase-out`. We invite researchers from Google Magenta, DDSP, and the wider open-science audio engineering community to audit, benchmark, and extend this work.
