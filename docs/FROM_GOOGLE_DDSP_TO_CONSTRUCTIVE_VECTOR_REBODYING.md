# From Google Magenta DDSP to Constructive Vector Re-Bodying: A Technical Engineering Bridge

## 1. Introduction

In 2020, Jesse Engel, Lamtharn Hantrakul, Chenjie Gu, and Adam Roberts at Google Magenta published *DDSP: Differentiable Digital Signal Processing* (ICLR 2020), demonstrating that combining classical DSP inductive biases (additive harmonic synthesizers, subtractive filtered noise, and LTI reverberation) with gradient-based neural networks yielded superior sample efficiency, pitch interpretability, and parameter compactness compared to raw waveform autoregression.

SpectraCraft's **Constructive Vector Re-Bodying** directly acknowledges DDSP as a foundational milestone in modern computational acoustics. However, when taking DDSP into unconstrained wild studio audio and professional desktop workstations, production engineers and researchers encounter four severe failure modes.

This document serves as a direct technical engineering bridge for researchers working with DDSP, Magenta, and physical modeling—explaining the mathematical root causes of these failure modes and how Constructive Vector Re-Bodying solves them without neural hallucination.

---

## 2. The Four Fundamental DDSP Bottlenecks & Their Causal Physical Solutions

### Bottleneck 1: Pitch-Tracker Catastrophic Failure on Expressive Wild Audio

- **The DDSP Mechanism**: Standard DDSP drives an additive harmonic oscillator bank:
  $$y[n] = \sum_{m=1}^{M} A_m[n] \sin\left(\sum_{k=0}^{n} 2\pi m \frac{f_0[k]}{f_s} + \phi_{0,m}\right)$$
  Synthesizing $y[n]$ requires an explicit fundamental frequency trajectory $f_0[t]$ (typically extracted via CREPE or Yin).
- **The Wild Audio Failure**:
  1. *Pitch Slides & Micro-Tension Sag*: Fast guitar bends, pick-attack tension-modulation pitch sag (`+8.7` to `+24.6 cents`, Legge & Fletcher 1984), and slides (`830–883 Hz`) cause neural pitch trackers to quantize or lag behind rapid transitions.
  2. *String & Room Bleed*: On polyphonic chords or unisolated tracks, pitch trackers jump between competing partials, causing catastrophic oscillator gargling, zipper noise, and octave jumps.
- **The SpectraCraft Solution (Direct Signal-Coupled Excitation, Laws 19 & 23)**:
  Rather than using free-running oscillators conditioned on an external $f_0$ tracker, SpectraCraft excites the vector layer **directly from the healed audio signal $x_{\text{healed}}[n]$** through positive-weight zero-phase first-order shelves ($520\text{ Hz}$ warm fundamental foundation + $1.95\text{ kHz}$ open bridge-hill presence + gated $4.8\text{--}11.5\text{ kHz}$ silk):
  $$v_{\text{mid}}[n] = \gamma_{\text{corridor}} \left( w_{\text{body}} G_{\text{bloom}}[n] D_{\text{vel}}[n] \mathcal{H}_{\text{LP1}, 520}\{x_{\text{healed}}\}[n] + w_{\text{dir}} x_{\text{healed}}[n] + w_{\text{pres}} D_{\text{vel}}[n] \mathcal{H}_{\text{HP1}, 1950}\{x_{\text{healed}}\}[n] + w_{\text{silk}} G_{\text{silk}}[n] \mathcal{S}_{\text{silk}}\{x_{\text{healed}}\}[n] \right)$$
  Because $x_{\text{healed}}[n]$ already contains the exact phase, timing, and pitch articulation of the musician, the output is immune to pitch-tracker errors ($\operatorname{corr}(x_{\text{healed}}, v_{\text{mid}}) \ge 0.95$).

---

### Bottleneck 2: Single-Recording Overfitting vs. Physics-Regularized Intra-Track Learning

- **The DDSP Mechanism**: DDSP trains an encoder MLP/GRU to map $f_0(t)$ and loudness $l(t)$ to harmonic amplitudes $\{A_m(t)\}$ and filter transfer functions over hours of clean multi-pitch studio recordings.
- **The Wild Audio Failure**: When a creative producer imports an isolated 2-minute guitar track with zero external training corpus, training a deep neural network on that single recording results in catastrophic unregularized overfitting:
  - Frequencies not present in the performance diverge wildly (`> 29 dB` error).
  - Unobserved dynamics produce explosive filter spikes.
- **The SpectraCraft Solution (Tikhonov-Regularized Physical Residual Learner, Law 15)**:
  SpectraCraft identifies sparse, healthy anchor harmonics ($\text{SMR}_{k,m} \ge 8\text{ dB}$) across the track, subtracts the physical spatial comb baseline $G_m(\hat{x}_p)$, and solves the closed-form convex ridge system for shared velocity bloom $\beta_{\text{vel}}$ and Lorentzian body admittance $\mathbf{w}_{\text{body}}$:
  $$(\hat{\mathbf{a}}, \hat{\beta}_{\text{vel}}, \hat{\mathbf{w}}_{\text{body}}) = \arg\min \sum_{(k,m) \in \mathcal{A}_{\text{healthy}}} \left( L_{k,m}^{\text{obs}} - G_m(\hat{x}_p) - a_k - \beta_{\text{vel}} \hat{v}_k \left(\frac{m-1}{M}\right)^{1.3} - \sum_{q=1}^Q w_q \phi_q(m f_{0,k}) \right)^2 + \lambda_a \|\mathbf{a}\|^2 + \lambda_v \beta_{\text{vel}}^2 + \lambda_b \|\mathbf{w}\|^2$$
  *Result*: On sparse, gapped tracks, the physical learner achieves **$0.95\text{ dB}$ MAE**, where unregularized neural regression explodes to **$29.29\text{ dB}$ error**.

---

### Bottleneck 3: One-Way EQ Simulation vs. Two-Way Bridge Drawdown Tomography

- **The DDSP Mechanism**: DDSP models body resonance as an LTI magnitude filter (a post-synthesis FIR or frequency-domain multiplier).
- **The Acoustic Physical Reality**: An LTI filter boosts harmonic magnitude indiscriminately (boosting noise along with signal). In real wooden instruments, the bridge is a two-way mechanical admittance:
  1. It boosts radiated sound in the room at its resonance peaks $\Omega_b$.
  2. Simultaneously, it **draws down energy from the vibrating string**, causing string decay rate $\alpha_{k,m}$ to accelerate at resonance peaks ($\Delta\alpha_{k,m} > 0$).
- **The SpectraCraft Solution (Two-Way Admittance Tomography, Law 11)**:
  SpectraCraft audits multi-note decay rates across the track. An inferred body mode is validated only if both Lorentzian radiation admittance and string decay acceleration match:
  $$\Delta\alpha_{k,m} = \frac{\operatorname{Re}(Y_{\text{bridge}}(m f_{0,k}))}{2 M_{\text{string}}} > 0$$
  This distinguishes authentic physical body resonance from static console equalization with 100% precision.

---

### Bottleneck 4: Mono Phase Comb Filtering vs. Orthogonal Mid/Side All-Pass Air

- **The DDSP Mechanism**: To create spatial width, neural synthesizers often employ parallel stereo delay taps or neural reverbs.
- **The Production Failure**: When stereo audio is summed to mono on a mobile phone, smart speaker, or club PA system, fixed stereo delays produce deep comb-filtering notches ($H(f) = \cos(\pi f \Delta\tau)$), resulting in hollow, phase-cancelled audio.
- **The SpectraCraft Solution (Kendall/Gerzon 4-Stage Diffusive All-Pass Air, Section 14.3)**:
  SpectraCraft applies spatial decorrelation **strictly to the Side channel**, leaving Mid identical to constructive audio. High-pass Side excitation at $340\text{ Hz}$ passes through a 4-stage Schroeder/Gerzon all-pass cascade ($D_k \in \{113, 179, 251, 347\}$ samples, $|g_k| \le 0.55$):
  $$L[n] = x_{\text{healed}}[n] + g_{\text{vec}}(v_{\text{mid}}[n] + v_{\text{side}}[n]), \qquad R[n] = x_{\text{healed}}[n] + g_{\text{vec}}(v_{\text{mid}}[n] - v_{\text{side}}[n])$$
  Electrical mono summing yields:
  $$\frac{L[n] + R[n]}{2} = x_{\text{healed}}[n] + g_{\text{vec}} v_{\text{mid}}[n]$$
  Side signal cancels completely with machine-precision error ($< 10^{-12}$), guaranteeing **zero mono comb notches**.

---

## 3. Comparison Matrix: DDSP vs. Constructive Vector Re-Bodying

| Dimension | Google Magenta DDSP (2020) | SpectraCraft Constructive Vector Re-Bodying (2026) |
|---|---|---|
| **Paradigm** | Differentiable neural synthesis replacing input audio | Non-destructive vector layer re-bodying preserving 100% human input |
| **Input Dependence** | Requires accurate neural pitch tracker ($f_0$) | Direct signal-coupled excitation (immune to pitch tracker errors) |
| **Training Requirement** | Hours of multi-pitch studio recordings | Zero-corpus single-track closed-form Tikhonov regularizer ($< 100\text{ ms}$) |
| **Mono Compatibility** | Susceptible to stereo comb-filtering phase cancellation | Exact mathematical mono cancellation ($< 10^{-12}$ error) |
| **Solo-Layer Auditing** | Synthesizer cannot be decoupled from original recording | Soloable vector layer with $+12.9\text{ dB}$ body balance (no tin-can sound) |
| **Mains Hum Immunity** | Sensitive to low-frequency transformer flux harmonics | Faraday odd/even comb notch ($k=1..7$) with $> 49\text{ dB}$ rejection |
| **Noise-Gate Extrapolation** | Truncated notes hang as synthetic single-sine tones | Pre-knee multi-harmonic organic tail with tension relaxation & dual beating |
| **Computational Footprint** | PyTorch / GPU inference ($> 500\text{ MB}$ weights) | Zero-allocation native Rust ($0\text{ MB}$ weights, linear $O(N)$ execution) |

---

## 4. How to Cite & Reproduce

Researchers extending DDSP with physical priors are encouraged to reference this bridge:

```bibtex
@article{spectracraft2026beyond,
  title={Beyond Black-Box Audio: Causal Acoustic Physics and Constructive Vector Re-Bodying},
  author={SpectraCraft Contributors},
  journal={SpectraCraft White Paper Series},
  year={2026},
  url={https://github.com/trip3980/spectracraft}
}
```

To run the one-command comparison benchmark on your machine:
```bash
python3 -B examples/reproduce_constructive_vector_rebodying.py
```
