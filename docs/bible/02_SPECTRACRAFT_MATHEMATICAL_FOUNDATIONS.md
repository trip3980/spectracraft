# SpectraCraft Mathematical & Physical Foundations

**Document ID**: `02_SPECTRACRAFT_MATHEMATICAL_FOUNDATIONS.md`\
**Purpose**: Complete mathematical formulation required by Google AI Studio to analyze, implement, verify, and extend SpectraCraft's causal physical estimators, damage detectors, conservative reconstruction operators, and zero-recording coupled-modal instruments.

## 1. Stiff Dispersive String & Bore Modal Physics

### 1.1 Continuous Transverse String PDE with Stiffness and Two-Term Damping

Let $y(x,t)$ denote transverse string displacement over spatial domain $x \in [0, L]$ and time $t \ge 0$, with tension $T$, linear mass density $\mu = \rho A$, Young's modulus $E$, cross-sectional moment of inertia $I$, frequency-independent viscous damping $\sigma_0 \ge 0$, frequency-dependent internal viscoelastic damping $\sigma_1 \ge 0$, and external excitation force density $f_{\text{ext}}(x,t)$:

$$
\mu \frac{\partial^2 y(x,t)}{\partial t^2} = T \frac{\partial^2 y(x,t)}{\partial x^2} - E I \frac{\partial^4 y(x,t)}{\partial x^4} - 2 \mu \sigma_0 \frac{\partial y(x,t)}{\partial t} + 2 \mu \sigma_1 \frac{\partial^3 y(x,t)}{\partial t \, \partial x^2} + f_{\text{ext}}(x,t)
$$

With hinged boundary conditions $y(0,t) = y(L,t) = 0$ and $y_{xx}(0,t) = y_{xx}(L,t) = 0$, the spatial eigenfunctions are $\phi_m(x) = \sin(m \pi x / L)$ for mode index $m \in \{1, 2, \dots, M\}$.

### 1.2 Modal Dispersion & Frequency-Dependent Decay Laws

Define fundamental wave speed $c = \sqrt{T/\mu}$, nominal fundamental $f_0 = \frac{c}{2L}$, and dimensionless bending inharmonicity parameter $B_{\text{stiff}} = \frac{\pi^2 E I}{T L^2}$:

$$
f_m(t) = m \, f_0(t) \, \psi_m(\theta_{\text{disp}}), \qquad \omega_m(t) = 2\pi f_m(t)
$$

where the instrument-family dispersion law $\psi_m(\theta_{\text{disp}})$ is:

* **Stiff Plucked / Bowed / Struck String**:

  $$
  \psi_m^{\text{string}}(B_{\text{stiff}}) = \sqrt{1 + B_{\text{stiff}} m^2}
  $$
* **Cylindrical / Conical Wind & Brass Bore (with radiation reactance end-correction $\delta_L(\omega)$)**:

  $$
  \psi_m^{\text{bore}}(c_1, c_2) = 1 + \frac{c_1}{m} + c_2 m^2
  $$
* **Free / Clamped Elastic Bar or Glass Resonator (bending-dominated dispersion)**:

  $$
  f_m^{\text{glass}} = f_0 \left(\frac{\lambda_m}{\lambda_1}\right)^2, \qquad \lambda_m \approx \left(m + \frac{1}{2}\right)\pi
  $$

The modal exponential decay rate $\alpha_m > 0$ (in $\text{s}^{-1}$, corresponding to $\frac{20}{\ln 10}\alpha_m \approx 8.6859\,\alpha_m\text{ dB/s}$) decomposes into air/viscous loss, internal viscoelastic bending loss, and bridge/radiation loss:

$$
\alpha_m = \sigma_0 + \sigma_1 \left(\frac{m \pi}{L}\right)^2 + \alpha_{\text{rad}}(m)
$$

## 2. Physical Cause Estimation: Pluck Excitation vs. Pickup / Equipment Transfer

### 2.1 Pluck Spatial Comb & Finite Contact-Width Roll-Off

For a finger or plectrum displacing the string to height $h_0$ at pluck coordinate $x_p \in (0, L)$ over finite contact width $w_p \in (0, \min(x_p, L-x_p))$, projecting the initial smoothed-triangle displacement onto $\phi_m(x)$ gives the modal displacement excitation amplitude:

$$
C_m^{\text{pluck}}(x_p, w_p, h_0) = \frac{2 h_0 L^2}{m^2 \pi^2 x_p (L - x_p)} \sin\!\left(\frac{m \pi x_p}{L}\right) \operatorname{sinc}\!\left(\frac{m w_p}{2 L}\right), \qquad \operatorname{sinc}(u) = \frac{\sin(\pi u)}{\pi u}
$$

Key physical signatures:

1. **Node Zeros**: Modes satisfying $\frac{m x_p}{L} \in \mathbb{Z}$ vanish ($C_m^{\text{pluck}} = 0$).
2. **Contact Softness**: Narrow plectrums ($w_p \to 0$) roll off at $O(m^{-2})$ ($-12\text{ dB/oct}$ in displacement), whereas wide finger pads ($w_p > 0$) add a low-pass sinc roll-off $O(m^{-3})$ ($-18\text{ dB/oct}$).

### 2.2 Magnetic Pickup Velocity Sensing, Dual-Coil Mixing & Signal-Chain Transfer

By Faraday's law, a magnetic pickup at position $x_u \in (0, L)$ with magnetic aperture width $w_u$ senses transverse string **velocity** $\dot{y}(x,t)$ (multiplying displacement modes by $i\omega_m$, tilting $-12\text{ dB/oct}$ displacement into $-6\text{ dB/oct}$ open-circuit voltage) filtered by its RLC resonant electrical transfer function $H_{\text{elec}}(\omega) = \frac{\omega_{\text{res}}^2}{\omega_{\text{res}}^2 - \omega^2 + i \omega (\omega_{\text{res}}/Q_{\text{res}})}$:

$$
H_m^{\text{single}}(x_u, w_u, \omega_m) = i \omega_m \sin\!\left(\frac{m \pi x_u}{L}\right) \operatorname{sinc}\!\left(\frac{m w_u}{2 L}\right) H_{\text{elec}}(\omega_m)
$$

For a **combined multi-pickup configuration** ($R$ coils at $x_{u,1}, \dots, x_{u,R}$ with complex wiring weights $g_r$, cascaded with cable/preamp/room response $H_{\text{chain}}(\omega)$):

$$
H_m^{\text{equip}}(\omega_m; \theta_{\text{equip}}) = i \omega_m H_{\text{chain}}(\omega_m) \sum_{r=1}^{R} g_r \sin\!\left(\frac{m \pi x_{u,r}}{L}\right) \operatorname{sinc}\!\left(\frac{m w_{u,r}}{2 L}\right)
$$

### 2.3 Single-Pluck Exchange Symmetry & Why Static Removal Diverges Between Combined and Single Pickups

For a single performance $k$ at time $t \ge 0$, the observed log-magnitude (in dB) of harmonic $m$ is:

$$
L_{k,m}(t) = 20 \log_{10} |A_{k,m}(t)| = G_m(x_{p,k}, w_{p,k}, h_{0,k}) + E_m(\omega_{k,m}; \theta_{\text{equip}}) - 8.6859 \, \alpha_{k,m}(x_{p,k}) \, t + \varepsilon_{k,m}(t)
$$

where $G_m = 20\log_{10}|C_m^{\text{pluck}}|$ and $E_m = 20\log_{10}|H_m^{\text{equip}}|$.

1. **Single-Pluck Non-Identifiability (`34.75 mm` error)**: In a single snapshot $L_{1,m}(0^+)$, $\sin(m\pi x_p/L)$ and $\sin(m\pi x_u/L)$ enter symmetrically as a product, and $\sin(m\pi(L-x)/L) = (-1)^{m+1}\sin(m\pi x/L)$ creates half-string reflection ambiguity $x \leftrightarrow L-x$ unless broken by asymmetric pickup placement, bridge coupling, or finite-width asymmetry.
2. **Static Mean Removal Operator (`32/96 -> 41/96` on combined pickups vs. single-pickup degradation)**: Subtracting the note-mean static profile $\bar{L}_{k,m} = \frac{1}{T}\int_0^T L_{k,m}(t)\,dt$ leaves the centered dynamic residual:

   $$
   \Delta^{\text{centered}} L_{k,m}(t) = L_{k,m}(t) - \bar{L}_{k,m} = -8.6859 \, \alpha_{k,m}(x_{p,k})\left(t - \frac{T}{2}\right) + \xi_{\text{nonlin},k,m}(t)
   $$
   * In **combined-pickup** recordings, interference between coils $g_1\sin(m\pi x_{u,1}/L) + g_2\sin(m\pi x_{u,2}/L)$ creates deep static comb notches that mask $\sin(m\pi x_p/L)$ in raw levels; removing $\bar{L}_{k,m}$ cancels the dual-coil static comb and exposes pluck-dependent nonlinear energy transfer $\xi_{\text{nonlin},k,m}(t)$ (`32/96 -> 41/96`).
   * In **single-pickup** recordings, $\bar{L}_{k,m}$ carries the cleanest high-SNR $\sin(m\pi x_p/L)$ spatial comb; subtracting $\bar{L}_{k,m}$ deletes the primary spatial-comb signal and leaves lower-SNR decay slopes, explaining why naive static removal degrades single-pickup identification.

### 2.4 Multi-Observation Joint Disentanglement Estimator (`34.75 mm -> 20.15 mm -> 19.40 mm -> 18.71 mm`)

Given $K \ge 2$ notes recorded on the **same equipment** $\theta_{\text{equip}}$ with varying musician pluck coordinates $\{x_{p,k}\}_{k=1}^K$ and note fundamentals $\{f_{0,k}\}_{k=1}^K$:

$$
\left(\hat{\theta}_{\text{equip}}, \{\hat{x}_{p,k}, \hat{w}_{p,k}, \hat{a}_{0,k}\}_{k=1}^K\right) = \arg\min_{\theta_{\text{equip}}, \{\theta_{\text{pluck},k}\}} \sum_{k=1}^{K} \sum_{m=1}^{M} w_{k,m} \, \rho_{\delta}\!\left(L_{k,m}(0^+) - a_{0,k} - G_m(x_{p,k}, w_{p,k}) - E_m(2\pi m f_{0,k}; \theta_{\text{equip}})\right) + \lambda_H \int \left|\frac{\partial^2 \ln |H_{\text{chain}}(\omega)|}{\partial (\ln \omega)^2}\right|^2 d(\ln\omega)
$$

where $\rho_\delta(r)$ is the Huber loss (preventing log-zero singularities at comb notches from dominating least squares) and $w_{k,m} = \operatorname{sigmoid}\!\left(\frac{\text{SNR}_{k,m}(0^+) - \tau_{\text{SNR}}}{s_0}\right)$.

**Identifiability Mechanism**:

* Across notes with different fundamentals $f_{0,k}$, physical frequency $\omega_{k,m} \approx 2\pi m f_{0,k}$ decouples from mode index $m$, separating frequency-locked chain EQ $H_{\text{chain}}(\omega)$ from mode-index-locked pickup comb $\sin(m\pi x_u/L)$.
* Because $x_u$ is shared across all $K$ equations (1 degree of freedom) while $x_{p,k}$ varies per note ($K$ degrees of freedom), the Cramér–Rao variance bound on $x_u$ shrinks as $O(1/K)$, sharpening each conditioned pluck estimate $\hat{x}_{p,k} \mid \hat{x}_u$. Swapping pickups mid-sequence breaks $\theta_{\text{equip},1} = \dots = \theta_{\text{equip},K}$, collapsing the estimator back to $K=1$ ambiguity.

## 3. Directed Temporal Trajectories & Complementary Channel Invariance

### 3.1 Static vs. Directed Trajectory Descriptors

Let $\tilde{L}_m(n) = L_m(n) - \frac{1}{M}\sum_{j=1}^M L_j(n)$ be gain-normalized frame log-harmonic amplitudes over frames $n \in \{0, \dots, N_f - 1\}$.

1. **Static Average Profile**:

   $$
   \bar{\mathbf{L}} = \frac{1}{N_f} \sum_{n=0}^{N_f - 1} \tilde{\mathbf{L}}(n) \in \mathbb{R}^M
   $$
2. **Directed Temporal Movement Descriptor** (local causal regression slopes across $S$ ordered note phases: attack $\mathcal{T}_1$, early sustain $\mathcal{T}_2$, late decay $\mathcal{T}_3$, plus inter-harmonic velocity covariance):

   $$
   v_m(n) = \frac{\sum_{\tau=-W}^{W} \tau \, \tilde{L}_m(n + \tau)}{\sum_{\tau=-W}^{W} \tau^2}, \qquad \mathbf{\Phi}_{\text{move}} = \left[ \{\bar{\mathbf{v}}_{\mathcal{T}_s}\}_{s=1}^{S}, \; \operatorname{vech}\!\left(\frac{1}{N_f}\sum_{n} \mathbf{v}(n)\mathbf{v}(n)^\top\right) \right]
   $$

### 3.2 Time-Reversal Falsification Operator (`103/240` Forward vs. `30/240` Reversed)

Define the time-reversal operator $(\mathcal{R}\tilde{\mathbf{L}})(n) = \tilde{\mathbf{L}}(N_f - 1 - n)$. Then:

* $\bar{\mathbf{L}}(\mathcal{R}\tilde{\mathbf{L}}) = \bar{\mathbf{L}}(\tilde{\mathbf{L}})$ (zero temporal order sensitivity).
* $\mathbf{v}(\mathcal{R}\tilde{\mathbf{L}})(n) = -\mathbf{v}(\tilde{\mathbf{L}})(N_f - 1 - n)$ and phase ordering reverses $(\mathcal{T}_1, \mathcal{T}_2, \mathcal{T}_3) \mapsto (\mathcal{T}_3, \mathcal{T}_2, \mathcal{T}_1)$.

In real plucked strings, attack transient dispersion, nonlinear longitudinal-to-transverse mode coupling during high-amplitude onset, and passive thermodynamic decay ($\alpha_m > 0$) are strictly irreversible. Reversing $\mathbf{\Phi}_{\text{move}}$ collapses accuracy below uniform-subset chance structure (`103/240 -> 30/240`).

### 3.3 Exact Invariance & Noise Sensitivity Proofs

1. **Fixed Harmonic Coloration** $\tilde{L}'_m(n) = \tilde{L}_m(n) + \tilde{c}_m$:
   * Static shift: $\bar{L}'_m - \bar{L}_m = \tilde{c}_m \neq 0$ (`103/240` predictions changed).
   * Trajectory shift: $v'_m(n) = \frac{\sum_\tau \tau (\tilde{L}_m(n+\tau) + \tilde{c}_m)}{\sum_\tau \tau^2} = v_m(n) + \tilde{c}_m \frac{\sum_{\tau=-W}^W \tau}{\sum_\tau \tau^2} = v_m(n)$ because $\sum_{\tau=-W}^W \tau = 0$ (**exact zero shift: `0/240` predictions changed**).
2. **Echo / Comb Interference** $y(t) = x(t) + \gamma x(t - \tau_e)$:
   * For exponential mode $A_m(t) = A_{m,0} e^{(-\alpha_m + i\omega_m)t}$, for $t > \tau_e$:

     $$
     A'_m(t) = A_m(t)\left(1 + \gamma e^{(\alpha_m - i\omega_m)\tau_e}\right) \implies L'_m(t) = L_m(t) + \underbrace{20\log_{10}\left|1 + \gamma e^{(\alpha_m - i\omega_m)\tau_e}\right|}_{\text{time-constant comb offset } \Delta_m^{\text{echo}}}
     $$

     Thus $\bar{\mathbf{L}}$ is corrupted across the entire note (`84/240` changed), whereas $v'_m(n) = v_m(n)$ everywhere except the narrow echo-onset transition $t \in [0, \tau_e]$ (`10/240` changed).
3. **Additive Broadband Noise** $\eta(t)$ with noise variance $\sigma_\eta^2$:
   * Variance of $\bar{L}_m$ scales as $\frac{\sigma_{\text{dB},m}^2}{N_f}$ (`3/240` changed).
   * Variance of slope $v_m(n)$ scales as $\frac{\sigma_{\text{dB},m}^2(n)}{\sum_{\tau=-W}^W \tau^2} = \frac{3 \, \sigma_{\text{dB},m}^2(n)}{W(W+1)(2W+1)}$, where $\sigma_{\text{dB},m}^2(n) \propto 10^{-\text{SNR}_m(n)/10}$ explodes in late decay (`27/240` changed).

### 3.4 SNR- & Coloration-Conditioned Precision Fusion

Given posterior log-likelihoods $\ell_{\text{static}}(\theta \mid \bar{\mathbf{L}})$ and $\ell_{\text{move}}(\theta \mid \mathbf{\Phi}_{\text{move}})$, fuse with precision weights $(\lambda_{\text{static}}, \lambda_{\text{move}})$:

$$
\hat{\theta}_{\text{fused}} = \arg\max_{\theta} \left[ \lambda_{\text{static}}(\widehat{\text{SNR}}, \hat{\sigma}_{\text{color}}^2) \, \ell_{\text{static}}(\theta) + \lambda_{\text{move}}(\widehat{\text{SNR}}, \hat{\sigma}_{\text{color}}^2) \, \ell_{\text{move}}(\theta) \right]
$$

where $\lambda_{\text{static}} = \frac{\widehat{\text{SNR}}_{\text{lin}}}{\widehat{\text{SNR}}_{\text{lin}} + \kappa_c \hat{\sigma}_{\text{color}}^2}$ and $\lambda_{\text{move}} = 1 - \lambda_{\text{static}}$, computing trajectory features exclusively over frames satisfying $\text{SNR}_m(n) \ge \tau_{\text{SNR}}$.

## 4. Joint Phase-Energy Defect Detection & Protective Safeguards

### 4.1 Analytic Harmonic Phasor & Phase-Cycle Prediction Residual

Extract complex harmonic phasor $Z_m(n) = A_m(n) e^{i\phi_m(n)}$ at frame $n$ (hop $H$ samples, sample rate $f_s$). Given instantaneous radian frequency estimate $\hat{\omega}_m(n)$ (from anchor harmonics via Section 5), the predicted phase at frame $n$ from frame $n-1$ is:

$$
\hat{\phi}_m(n \mid n-1) = \phi_m(n-1) + \frac{\hat{\omega}_m(n-1) + \hat{\omega}_m(n)}{2} \frac{H}{f_s}
$$

Define the wrapped phase-cycle innovation $\epsilon_{\phi,m}(n)$ and circular phase incoherence $\kappa_{\phi,m}(n) \in [0, 2]$:

$$
\epsilon_{\phi,m}(n) = \operatorname{atan2}\!\left(\sin(\phi_m(n) - \hat{\phi}_m(n \mid n-1)), \; \cos(\phi_m(n) - \hat{\phi}_m(n \mid n-1))\right), \qquad \kappa_{\phi,m}(n) = 1 - \cos(\epsilon_{\phi,m}(n))
$$

### 4.2 Bidirectional Energy Excursion & Joint Energy-Phase Statistic (`0/96 -> 11/96 -> 36/96`)

Let $\hat{L}_m^{\text{bg}}(n)$ be the robust local damped-trend prediction interpolated from flanking context $[n-W_b, n-\delta) \cup (n+\delta, n+W_b]$. Define:

* **Instantaneous Energy Drop**: $r_{E,m}(n) = \max\!\left(0, \; \hat{L}_m^{\text{bg}}(n) - L_m(n)\right)$ *(alone detects `0/96` at zero-false-alarm specificity because natural comb notches also have low energy)*.
* **Disappear-and-Return Excursion**:

  $$
  r_{\text{ret},m}(n) = \max\!\left(0, \; \min\!\left(\bar{L}_m^{\text{pre}}(n) - L_m(n), \; \bar{L}_m^{\text{post}}(n) - L_m(n)\right)\right)
  $$

  *(alone detects `11/96`)*.
* **Joint Energy-Movement + Phase-Cycle Statistic** *(detects `36/96`)*:

  $$
  S_m(n) = w_E \frac{r_{E,m}(n)}{\hat{\sigma}_{E,m}} + w_{\text{ret}} \frac{r_{\text{ret},m}(n)}{\hat{\sigma}_{E,m}} + w_\phi \sqrt{\operatorname{SNR}_{\text{lin},m}^{\text{bg}}(n)} \, \kappa_{\phi,m}(n) + w_{\Delta\phi} \left|\epsilon_{\phi,m}(n+1) + \epsilon_{\phi,m}(n)\right|
  $$

### 4.3 Safeguard 1: Faint-Harmonic Noise-Floor Gate (`51 -> 0` False Alarms Across `720` Fading Sections)

When a harmonic fades near noise floor $\hat{N}_{\text{floor},m}(n)$, complex Gaussian noise induces Rician envelope dips and phase variance $\operatorname{Var}(\epsilon_{\phi,m}) \approx \frac{1}{2 \, \text{SNR}_{\text{lin},m}}$. Define background floor margin $\Gamma_m(n) = \hat{L}_m^{\text{bg}}(n) - \hat{N}_{\text{floor},m}(n)$ and relative harmonic salience $\Gamma_{\text{rel},m}(n) = \hat{L}_m^{\text{bg}}(n) - L_{\text{frame-total}}(n)$:

$$
G_{\text{floor}}(m,n) = \mathbb{I}\!\left[\Gamma_m(n) \ge \tau_{\text{floor}}\right] \cdot \mathbb{I}\!\left[\Gamma_{\text{rel},m}(n) \ge \tau_{\text{rel}}\right], \qquad \tau_{\text{crit},m}(n) = \tau_0 + \frac{c_{\text{var}}}{10^{\Gamma_m(n)/10}}
$$

A candidate defect requires $G_{\text{floor}}(m,n) = 1$ and $S_m(n) > \tau_{\text{crit},m}(n)$.

### 4.4 Safeguard 2: Quasi-Periodic Modulation Veto & Cross-Mode Physical Resolution (`3–4 Hz` Pulsation vs. Repeated Glitches)

1. **Single-Harmonic Envelope Autocorrelation Gate**: Over detrended envelope $e_m(n) = L_m(n) - \hat{L}_m^{\text{trend}}(n)$ on window $W_{\text{mod}}$, test modulation lags $\ell \in \left[\lfloor f_{\text{frame}}/12 \rfloor, \lceil f_{\text{frame}}/1.5 \rceil\right]$ (covering `1.5–12 Hz`, including `3 Hz` and `4 Hz` vibrato/tremolo/beating):

   $$
   \rho_{\text{per},m}(n) = \max_{\ell} \frac{\sum_{k \in \mathcal{W}(n)} e_m(k) \, e_m(k - \ell)}{\sum_{k \in \mathcal{W}(n)} e_m^2(k)}
   $$

   Vetoing whenever $\rho_{\text{per},m} \ge \tau_{\text{per}}$ eliminates `96/96` false alarms at `3 Hz` and `4 Hz`, **but also suppresses periodic digital dropouts (`42 -> 0`)**.

2. **Cross-Mode Physical Upgrade (Resolving the Repeated-Defect Blind Spot)**: Natural `3–4 Hz` musical pulsation arises from either (a) vibrato sweep across a smooth resonance curve $H_{\text{body}}(\omega)$, where $e_m(n) \approx \frac{\partial L_m}{\partial \omega} \Delta \omega_m(n)$ co-varies smoothly with instantaneous pitch deviation $\Delta f_0(n)$, or (b) two-mode sympathetic beating between closely spaced eigenfrequencies $\omega_{A,m}, \omega_{B,k}$ with $|\omega_{A,m} - \omega_{B,k}| = 2\pi f_{\text{beat}}$, whose complex phasor follows a two-exponential sum $c_1 e^{(-\alpha_1 + i\omega_1)t} + c_2 e^{(-\alpha_2 + i\omega_2)t}$ with deterministic $\pi$-phase jump **only** at exact destructive zero crossings and smooth waveform continuity everywhere else. In contrast, periodic digital packet/frame glitches strike **simultaneously across non-resonant harmonics** with rectangular/step edge derivatives and violate two-exponential Prony/ESPRIT rank-2 residual error $R_{\text{Prony},m}(n)$:

   $$
   G_{\text{phys-pulse}}(m,n) = \mathbb{I}\!\left[ \rho_{\text{per},m}(n) < \tau_{\text{per}} \; \lor \; \left( R_{\text{Prony},m}(n) > \tau_{\text{Prony}} \land C_{\text{sync-glitch}}(n) > \tau_{\text{sync}} \right) \right]
   $$

## 5. Cross-Instrument Coupled Harmonic Prediction & Selective Restoration

### 5.1 Coupled Multi-Harmonic Fundamental & Formant-Pulling Predictor (6-Instrument Law)

Given observed harmonic tracks $\{f_j(t), A_j(t)\}_{j=1}^M$, estimate instantaneous fundamental $\hat{f}_0^{(-m)}(t)$ leaving out target harmonic $m$:

$$
\hat{f}_0^{(-m)}(t) = \frac{\sum_{j \neq m} w_j(t) \, \frac{f_j(t)}{j \, \psi_j(\hat{\theta}_{\text{disp}})}}{\sum_{j \neq m} w_j(t)}, \qquad w_j(t) = \operatorname{SNR}_{\text{lin},j}(t) \, j^2
$$

Include resonator/vocal-tract phase-pulling coupling (critical for Soprano vibrato, where $34.30\text{ cents} \to 4.75\text{ cents}$): when harmonic $\omega_m(t) = 2\pi m f_0(t)$ sweeps through a vocal-tract or body formant resonance $H_{\text{res}}(\omega) = |H_{\text{res}}(\omega)| e^{i\theta_{\text{res}}(\omega)}$, the output instantaneous frequency acquires an FM-AM group-delay shift $-\tau_g(\omega_m) = \frac{\partial \theta_{\text{res}}}{\partial \omega}(\omega_m)$:

$$
\hat{f}_m^{\text{rel}}(t) = m \, \hat{f}_0^{(-m)}(t) \, \psi_m(\hat{\theta}_{\text{disp}}) + m \, \dot{\hat{f}}_0^{(-m)}(t) \, \frac{\partial \theta_{\text{res}}}{\partial \omega}\!\left(2\pi m \hat{f}_0^{(-m)}(t)\right)
$$

Prediction error is evaluated strictly in cents:

$$
E_{\text{cents},m}(t) = 1200 \left| \log_2\!\left(\frac{f_m^{\text{obs}}(t)}{\hat{f}_m^{\text{rel}}(t)}\right) \right|
$$

### 5.2 Why Digital Noise-Reduction Damage Fails Under Subtractive Correction (`50/56` Worsened)

Let true clean STFT be $S(k,n)$ and noise be $N(k,n)$.

* **Case A — Additive Exogenous Contamination**: $Y(k,n) = S(k,n) + D(k,n)$, where $D(k,n)$ lies off the coupled harmonic manifold $\mathcal{M}_{\text{harm}}(n) = \{k : \min_m |\omega_k - 2\pi \hat{f}_m^{\text{rel}}(n)| \le \Delta\omega_m\}$. High-threshold shrinkage subtraction $\hat{S}(k,n) = Y(k,n) - \hat{D}(k,n)$ yields $\mathbb{E}[\|\hat{S} - S\|_2^2] < \|Y - S\|_2^2$ whenever $|\hat{D} - D| < |D|$ (`298/298` and `208/208` wins).
* **Case B — Multiplicative Spectral-Gating Noise Reduction**: $Y_{\text{NR}}(k,n) = G_{\text{NR}}(k,n)(S(k,n) + N(k,n))$ with $G_{\text{NR}}(k,n) \in [0,1]$. Expanding the error relative to $S$:

  $$
  Y_{\text{NR}}(k,n) - S(k,n) = -\underbrace{\left(1 - G_{\text{NR}}(k,n)\right) S(k,n)}_{\text{Signal Erosion } E_{\text{erode}}} + \underbrace{G_{\text{NR}}(k,n) N(k,n)}_{\text{Musical Noise } D_{\text{MN}}}
  $$

  Applying an anomaly-subtraction operator $-\Delta_{\text{sub}}(k,n)$ increases total energy deficit whenever $\operatorname{Re}\langle \Delta_{\text{sub}}, E_{\text{erode}} \rangle > 0$, increasing MSE:

  $$
  \left\| Y_{\text{NR}} - \Delta_{\text{sub}} - S \right\|_2^2 = \left\| E_{\text{erode}} + \Delta_{\text{sub}} - D_{\text{MN}} \right\|_2^2 > \left\| Y_{\text{NR}} - S \right\|_2^2
  $$

  Therefore, whenever pre-screening detects spectral-gating signatures (patchy zeroed time-frequency islands + abrupt kurtosis spikes), SpectraCraft **must disable subtractive cleanup** and route exclusively to **conservative additive modal inpainting** of eroded harmonics.

## 6. Conservative Partial Shrinkage & Local Masked Conditional Reconstruction

### 6.1 Optimal Partial Interpolation Operator (`237/237` Improved, `0` Worsened)

Across a detected defect interval $n \in [n_1, n_2]$ on harmonic $m$, let $Z_m^{\text{obs}}(n) = A_m^{\text{obs}}(n) e^{i\phi_m^{\text{obs}}(n)}$ be the observed state and $\hat{Z}_m^{\text{phys}}(n) = \hat{A}_m^{\text{phys}}(n) e^{i\hat{\phi}_m^{\text{phys}}(n)}$ be the physically predicted modal interpolation (integrating instantaneous frequency $\hat{\omega}_m(n)$ for phase continuity and log-linear/modal-decay interpolation for amplitude).

The **Conservative Partial Reconstruction Operator** blends in log-amplitude and phase-coherent complex space with smooth boundary taper $w_{\text{taper}}(n) \in [0, 1]$ (raised-cosine ramps at $n_1, n_2$) and empirical-Bayes shrinkage factor $\beta_m(n) \in (0, \beta_{\max}]$, $\beta_{\max} \le 0.65$:

$$
\beta_m(n) = \beta_{\max} \, w_{\text{taper}}(n) \, p_{\text{defect}}(m,n) \, \frac{\hat{\sigma}_{\text{obs},m}^2(n)}{\hat{\sigma}_{\text{obs},m}^2(n) + \hat{\sigma}_{\text{phys},m}^2(n)}
$$

$$
\hat{L}_m^{\text{part}}(n) = \left(1 - \beta_m(n)\right) L_m^{\text{obs}}(n) + \beta_m(n) \hat{L}_m^{\text{phys}}(n), \qquad \hat{A}_m^{\text{part}}(n) = 10^{\hat{L}_m^{\text{part}}(n)/20}
$$

$$
\hat{\phi}_m^{\text{part}}(n) = \operatorname{arg}\!\left( (1 - \beta_m(n)) e^{i\phi_m^{\text{obs}}(n)} + \beta_m(n) e^{i\hat{\phi}_m^{\text{phys}}(n)} \right)
$$

### 6.2 Theorem: Local Masked Reconstruction vs. Complete Resynthesis Under Model Discrepancy

Decompose the time-frequency/modal representation into clean measured coordinates $\mathcal{C}$ ($|\mathcal{C}| = (1-\rho)N$, $\rho \in (0,1)$) and damaged/missing coordinates $\mathcal{D}$ ($|\mathcal{D}| = \rho N$). Suppose raw audio has error $0$ on $\mathcal{C}$ and mean squared error $\delta_{\text{dmg}}^2$ per coordinate on $\mathcal{D}$ ($\text{MSE}_{\text{raw}} = \rho \, \delta_{\text{dmg}}^2$). Suppose physical model $\hat{s}_{\text{phys}}(\hat{\theta})$ has model-specification bias $\epsilon_{\text{model}}^2$ per coordinate across $\mathcal{C} \cup \mathcal{D}$.

1. **Complete Reconstruction** ($\hat{s}_{\text{complete}} = \hat{s}_{\text{phys}}(\hat{\theta})$ on $\mathcal{C} \cup \mathcal{D}$):

   $$
   \text{MSE}_{\text{complete}} = (1 - \rho)\epsilon_{\text{model}}^2 + \rho\epsilon_{\text{model}}^2 = \epsilon_{\text{model}}^2
   $$

   Complete reconstruction improves over raw damaged audio **if and only if**:

   $$
   \epsilon_{\text{model}}^2 < \rho \, \delta_{\text{dmg}}^2
   $$

   When damaged fraction $\rho$ is small (e.g., $\rho = 0.10$), even a small model discrepancy $\epsilon_{\text{model}}^2 > 0.10 \, \delta_{\text{dmg}}^2$ makes complete reconstruction **worse than doing nothing** (`118/120 -> 36/120 -> 6/120`).

2. **Local Masked Conditional Reconstruction** ($\hat{s}_{\text{local}}\big|_{\mathcal{C}} = y^{\text{obs}}\big|_{\mathcal{C}}$, $\hat{s}_{\text{local}}\big|_{\mathcal{D}} = (1-\beta)y^{\text{obs}}\big|_{\mathcal{D}} + \beta \hat{s}_{\text{phys}}(\hat{\theta} \mid y^{\text{obs}}\big|_{\mathcal{C}})\big|_{\mathcal{D}}$):

   $$
   \text{MSE}_{\text{local}} = 0 + \rho \, \mathbb{E}\!\left[\left((1-\beta)\delta + \beta \epsilon_{\text{cond}}\right)^2\right]
   $$

   Even at $\beta = 1$, $\text{MSE}_{\text{local}} = \rho \, \epsilon_{\text{cond}}^2 \le \rho \, \epsilon_{\text{model}}^2$, tolerating **$1/\rho$ times larger model error** than complete reconstruction, and with optimal shrinkage $\beta^\star = \frac{\delta_{\text{dmg}}^2}{\delta_{\text{dmg}}^2 + \epsilon_{\text{cond}}^2}$, $\text{MSE}_{\text{local}} = \rho \frac{\delta_{\text{dmg}}^2 \epsilon_{\text{cond}}^2}{\delta_{\text{dmg}}^2 + \epsilon_{\text{cond}}^2} < \rho \, \delta_{\text{dmg}}^2 = \text{MSE}_{\text{raw}}$ for **every** finite $\epsilon_{\text{cond}}^2 < \infty$ (`120/120 -> 84/120 -> 53/120`).

**Waveform Injection Rule (Residual Synthesis Identity)**: Never replace the waveform with $\sum_m \hat{s}_m$. Synthesize only the **masked local correction delta** and add it to the original waveform $y^{\text{obs}}[n]$:

$$
\hat{y}[n] = y^{\text{obs}}[n] + \sum_{(m,k) \in \mathcal{D}} w_{\text{mask}}(m,k) \left( \hat{s}_{m,k}^{\text{part}}[n] - s_{m,k}^{\text{obs}}[n] \right)
$$

This guarantees bit-identical preservation ($\hat{y}[n] \equiv y^{\text{obs}}[n]$) everywhere $w_{\text{mask}} = 0$.

## 7. Onset Physics vs. Continuous Intra-Note Expression State-Space

### 7.1 Missing-Harmonic Onset Estimator (`4.85 dB -> 3.53 dB` Across `3,360` Experiments)

At note onset $t_0^+$, observe surviving harmonics $m \in \mathcal{O}$ and reconstruct missing/corrupted harmonics $m \in \mathcal{U}$ by solving the low-dimensional inverse problem $\hat{\theta}_{\text{onset}} = (\hat{x}_p, \hat{w}_p, \hat{a}_0)$ conditioned on session equipment $\hat{\theta}_{\text{equip}}$:

$$
\hat{\theta}_{\text{onset}} = \arg\min_{x_p \in (0,L), \, w_p > 0, \, a_0} \sum_{m \in \mathcal{O}} w_m \, \rho_\delta\!\left(L_m^{\text{obs}}(t_0^+) - a_0 - G_m(x_p, w_p) - E_m(\omega_m; \hat{\theta}_{\text{equip}})\right)
$$

$$
\hat{L}_m^{\text{onset}}(t_0^+) = \hat{a}_0 + G_m(\hat{x}_p, \hat{w}_p) + E_m(\omega_m; \hat{\theta}_{\text{equip}}), \qquad \forall m \in \mathcal{U}
$$

### 7.2 Post-Onset Continuous Expressive Control Filter

For $t > t_0$, ongoing human expression $\mathbf{u}(t) = [\Delta f_0(t), \, \Delta \alpha_{\text{damp}}(t), \, F_{\text{repick}}(t), \, \mathbf{x}_{\text{formant}}(t)]^\top$ is tracked online from surviving harmonics $m \in \mathcal{O}(t)$ via a coupled Extended Kalman / State-Space Modal Tracker and propagated to missing harmonics $m \in \mathcal{U}(t)$:

$$
z_m[n+1] = e^{(-\alpha_m(\mathbf{u}[n]) + i \omega_m(\mathbf{u}[n])) / f_s} \, z_m[n] + b_m(\hat{x}_p, \hat{w}_p) \, F_{\text{repick}}[n]
$$

Note: Pitch bend $\Delta f_0[n]$ updates $\omega_m(\mathbf{u}[n])$ directly inside the complex rotation factor $e^{i\omega_m[n]/f_s}$ while keeping complex state $z_m[n]$ continuous, so **an already-ringing string shifts pitch smoothly without resetting phase or losing stored energy**, and a re-pick $F_{\text{repick}}[n] \neq 0$ adds complex momentum vectorially onto existing vibration $z_m[n]$.

## 8. Zero-Recording Coupled-Modal Instrument Synthesis (`Twin String` & Cross-Ontology Hybrids)

### 8.1 Two-System Coupled Mechanical ODEs (`Twin String` Hamiltonian + Dissipation)

Consider Primary Resonator $A$ ($M_A$ modes, e.g., $M_A = 19$) with modal coordinates $\mathbf{q}_A(t) \in \mathbb{R}^{M_A}$ (mass matrix $\mathbf{M}_A = \operatorname{diag}(\mu_{A,1}, \dots, \mu_{A,M_A})$) mechanically coupled at bridge/coupling coordinate $x_c$ through passive spring stiffness $k_c \ge 0$ and dashpot damping $d_c \ge 0$ to Secondary Sympathetic Resonator $B$ ($M_B$ modes) with modal coordinates $\mathbf{q}_B(t) \in \mathbb{R}^{M_B}$:

Define coupling mode-shape projection vectors $\boldsymbol{\psi}_A = [\phi_{A,1}(x_{c,A}), \dots, \phi_{A,M_A}(x_{c,A})]^\top$ and $\boldsymbol{\psi}_B = [\phi_{B,1}(x_{c,B}), \dots, \phi_{B,M_B}(x_{c,B})]^\top$. Relative bridge displacement and velocity are:

$$
\Delta u_c(t) = \boldsymbol{\psi}_A^\top \mathbf{q}_A(t) - \boldsymbol{\psi}_B^\top \mathbf{q}_B(t), \qquad \Delta \dot{u}_c(t) = \boldsymbol{\psi}_A^\top \dot{\mathbf{q}}_A(t) - \boldsymbol{\psi}_B^\top \dot{\mathbf{q}}_B(t)
$$

The coupled equations of motion are:

$$
\mathbf{M}_A \ddot{\mathbf{q}}_A + \mathbf{D}_A \dot{\mathbf{q}}_A + \mathbf{K}_A \mathbf{q}_A + \boldsymbol{\psi}_A \left(k_c \Delta u_c + d_c \Delta \dot{u}_c\right) = \mathbf{f}_{\text{exc}}(t; x_p, w_p, v_{\text{strike}})
$$

$$
\mathbf{M}_B \ddot{\mathbf{q}}_B + \mathbf{D}_B \dot{\mathbf{q}}_B + \mathbf{K}_B \mathbf{q}_B - \boldsymbol{\psi}_B \left(k_c \Delta u_c + d_c \Delta \dot{u}_c\right) = \mathbf{0}
$$

where $\mathbf{D}_A = 2 \mathbf{M}_A \operatorname{diag}(\alpha_{A,m})$, $\mathbf{K}_A = \mathbf{M}_A \operatorname{diag}(\omega_{A,m}^2)$, $\mathbf{D}_B = 2 \mathbf{M}_B \operatorname{diag}(\alpha_{B,k})$, $\mathbf{K}_B = \mathbf{M}_B \operatorname{diag}(\omega_{B,k}^2)$.

### 8.2 Strict Passivity & Unconditional Stability Proof

Total stored mechanical energy of the coupled instrument is:

$$
\mathcal{E}(t) = \frac{1}{2}\dot{\mathbf{q}}_A^\top \mathbf{M}_A \dot{\mathbf{q}}_A + \frac{1}{2}\mathbf{q}_A^\top \mathbf{K}_A \mathbf{q}_A + \frac{1}{2}\dot{\mathbf{q}}_B^\top \mathbf{M}_B \dot{\mathbf{q}}_B + \frac{1}{2}\mathbf{q}_B^\top \mathbf{K}_B \mathbf{q}_B + \frac{1}{2} k_c (\Delta u_c)^2 \ge 0
$$

Differentiating along trajectories yields exact power balance:

$$
\frac{d\mathcal{E}(t)}{dt} = \dot{\mathbf{q}}_A^\top \mathbf{f}_{\text{exc}}(t) - \underbrace{\left(\dot{\mathbf{q}}_A^\top \mathbf{D}_A \dot{\mathbf{q}}_A + \dot{\mathbf{q}}_B^\top \mathbf{D}_B \dot{\mathbf{q}}_B + d_c (\Delta \dot{u}_c)^2\right)}_{\mathcal{P}_{\text{diss}}(t) \ge 0}
$$

Whenever $\mathbf{M}_{A,B} \succ 0$, $\mathbf{K}_{A,B} \succ 0$, $\mathbf{D}_{A,B} \succeq 0$, $k_c \ge 0$, and $d_c \ge 0$, the system is **strictly passive**: free decay satisfies $\frac{d\mathcal{E}}{dt} \le 0$ for every coupling strength $k_c \in [0, \infty)$.

### 8.3 Unconditionally Stable Discrete-Time Bilinear / Symplectic Solver (Real-Time Rust & WebAudio)

Stack state $\mathbf{q} = [\mathbf{q}_A^\top, \mathbf{q}_B^\top]^\top \in \mathbb{R}^{M_A + M_B}$, $\mathbf{v} = \dot{\mathbf{q}}$, total mass $\mathbf{M} = \operatorname{blkdiag}(\mathbf{M}_A, \mathbf{M}_B)$, total damping $\mathbf{D} = \operatorname{blkdiag}(\mathbf{D}_A, \mathbf{D}_B) + d_c \boldsymbol{\gamma}\boldsymbol{\gamma}^\top$, and total stiffness $\mathbf{K} = \operatorname{blkdiag}(\mathbf{K}_A, \mathbf{K}_B) + k_c \boldsymbol{\gamma}\boldsymbol{\gamma}^\top$, where $\boldsymbol{\gamma} = [\boldsymbol{\psi}_A^\top, -\boldsymbol{\psi}_B^\top]^\top$.

Using the energy-preserving Midpoint / Trapezoidal (Tustin) step with sample period $\Delta t = 1/f_s$:

$$
\left(\mathbf{M} + \frac{\Delta t}{2}\mathbf{D} + \frac{\Delta t^2}{4}\mathbf{K}\right) \mathbf{v}^{n+1} = \left(\mathbf{M} - \frac{\Delta t}{2}\mathbf{D} - \frac{\Delta t^2}{4}\mathbf{K}\right)\mathbf{v}^{n} - \Delta t \, \mathbf{K} \mathbf{q}^{n} + \frac{\Delta t}{2}\left(\mathbf{f}^{n} + \mathbf{f}^{n+1}\right)
$$

$$
\mathbf{q}^{n+1} = \mathbf{q}^{n} + \frac{\Delta t}{2}\left(\mathbf{v}^{n} + \mathbf{v}^{n+1}\right)
$$

**Fast $O(M_A + M_B)$ Sherman–Morrison Real-Time Solve**: Because $\mathbf{M} + \frac{\Delta t}{2}\mathbf{D} + \frac{\Delta t^2}{4}\mathbf{K} = \boldsymbol{\Lambda} + c_\gamma \boldsymbol{\gamma}\boldsymbol{\gamma}^\top$ is a **diagonal matrix $\boldsymbol{\Lambda}$ plus a rank-1 coupling outer product** (with $c_\gamma = \frac{\Delta t}{2}d_c + \frac{\Delta t^2}{4}k_c$), its exact inverse requires **zero matrix factorization** and runs in $O(M_A + M_B)$ operations per audio sample:

$$
\left(\boldsymbol{\Lambda} + c_\gamma \boldsymbol{\gamma}\boldsymbol{\gamma}^\top\right)^{-1} \mathbf{r} = \boldsymbol{\Lambda}^{-1}\mathbf{r} - \frac{c_\gamma \left(\boldsymbol{\gamma}^\top \boldsymbol{\Lambda}^{-1}\mathbf{r}\right)}{1 + c_\gamma \left(\boldsymbol{\gamma}^\top \boldsymbol{\Lambda}^{-1}\boldsymbol{\gamma}\right)} \boldsymbol{\Lambda}^{-1}\boldsymbol{\gamma}
$$

Output mix readout (reproducing all four `Twin String` regimes cleanly):

$$
y_{\text{out}}[n] = g_A \sum_{m=1}^{M_A} \phi_{A,m}(x_{u,A}) \, v_{A,m}^{n} + g_B \sum_{k=1}^{M_B} \phi_{B,k}(x_{u,B}) \, v_{B,k}^{n}
$$

* `0–6 s` (Original instrument): $(g_A = 1, g_B = 0, k_c = k_{c,0}, x_p = x_{p,0})$
* `6–12 s` (Shifted finger placement): $x_p \leftarrow x_{p,1}$
* `12–18 s` (Increased coupled resonance): $(g_A = 1, g_B = 0.5, k_c \leftarrow k_{c,\text{high}})$
* `18–24 s` (Secondary sympathetic resonator alone): $(g_A = 0, g_B = 1, k_c = k_{c,\text{high}})$

### 8.4 Composable Cross-Ontology Instrument Design Algebra

To synthesize an unfamiliar hybrid instrument without recordings (e.g., *"vibration of a cello + resonance of glass + attack of a piano + continuous responsiveness of a human voice"*), compose four modular physical operators inside the passive state-space above:

1. **Excitation Operator $\mathcal{F}_{\text{exc}}$ (e.g., Piano Nonlinear Felt Hammer)**: Hammer mass $m_h$ striking at $x_p$ with initial velocity $v_{\text{strike}}$ and Hertzian nonlinear felt compression exponent $p_h \in [2.2, 3.5]$, hysteretic felt relaxation $\tau_{\text{felt}}$:

   $$
   F_{\text{hammer}}(t) = K_h \max\!\left(0, \; y_h(t) - y_A(x_p, t)\right)^{p_h} \left(1 + \tau_{\text{felt}} \frac{d}{dt}\left(y_h(t) - y_A(x_p, t)\right)\right)_+
   $$
2. **Primary Vibrator $\mathcal{V}_A$ (e.g., Cello String Eigenstructure)**: Low-inharmonicity stiff-string dispersion $\psi_{A,m} = \sqrt{1 + B_{\text{cello}} m^2}$ with continuous bow/sustain or plucked excitation option.
3. **Coupled Secondary Body $\mathcal{V}_B$ (e.g., Glass Modal Resonator)**: Non-harmonic bending-plate/shell modal ratios $\omega_{B,k} = \omega_{B,1} \eta_k^{\text{glass}}$ with ultra-high-$Q$ low internal viscoelastic loss ($\alpha_{B,k} \in [0.15, 1.2]\text{ s}^{-1}$), coupled via rank-1 bridge admittance $(k_c, d_c)$ using the $O(M_A + M_B)$ Sherman–Morrison update.
4. **Continuous Vocal-Tract Expressive Filter $\mathcal{H}_{\text{voice}}(\mathbf{u}(t))$**: Time-varying cascade/parallel passive biquad formant bank $\{F_1(t), F_2(t), F_3(t), F_4(t)\}$ plus continuous fundamental vibrato/portamento trajectory $f_0(t)$ controlled in real time by human gesture $\mathbf{u}(t)$.

To determine whether a recording feature is **physically explainable**, **causally ambiguous**, or **credible evidence of artificial interference**, evaluate three dimensionless physical residuals at every frame:

1. **Thermodynamic Passivity Violation Residual** (detects impossible energy injection without onset/re-pick transient signature):

   $$
   R_{\text{passivity}}(n) = \frac{\max\!\left(0, \; \hat{\mathcal{E}}(n) - \hat{\mathcal{E}}(n-1) + \Delta t \, \hat{\mathcal{P}}_{\text{diss,min}}(n) - \hat{\mathcal{W}}_{\text{exc}}(n)\right)}{\hat{\mathcal{E}}(n-1) + \epsilon_0}
   $$
2. **Dispersion & Formant Co-Modulation Residual** (detects out-of-manifold whistles and uncoupled frequency drift):

   $$
   R_{\text{disp},m}(n) = \frac{E_{\text{cents},m}(n)}{\hat{\sigma}_{\text{cents},m}}
   $$
3. **Coupled Two-Body Energy Exchange Residual** (separates intentional sympathetic resonance from exogenous shimmer): Under genuine passive coupling between primary mode $m$ and secondary resonance $k$, total pair energy $\mathcal{E}_{m,k}(n) = \mathcal{E}_{A,m}(n) + \mathcal{E}_{B,k}(n)$ decays monotonically without upward jumps, and envelope anti-correlation satisfies $\dot{\mathcal{E}}_{A,m} + 2\alpha_{A,m}\mathcal{E}_{A,m} \approx -(\dot{\mathcal{E}}_{B,k} + 2\alpha_{B,k}\mathcal{E}_{B,k})$. Exogenous digital shimmer violates energy anti-correlation ($R_{\text{couple}}(n) \gg 1$).

**Decision Partition**:

* $\max(R_{\text{passivity}}, R_{\text{disp}}, R_{\text{couple}}) \le \tau_{\text{phys}}$ $\implies$ **Physically Explainable** (preserve untouched unless explicit `Mode::KnownInstrumentRestoration` excludes coupled resonator $B$).
* $R_{\text{couple}} \le \tau_{\text{phys}}$ but secondary body $B \notin \text{Ontology}(\mathcal{I}_{\text{declared}})$ $\implies$ **Causally Ambiguous (`One Sound, Two Causes`)** — require user/ontology confirmation before modification.
* $R_{\text{passivity}} > \tau_{\text{crit}}$ or $R_{\text{disp}} > \tau_{\text{crit}}$ (with $G_{\text{floor}} = 1$) $\implies$ **Credible Artificial Interference** — route to local masked shrinkage reconstruction ($\beta \le 0.65$).