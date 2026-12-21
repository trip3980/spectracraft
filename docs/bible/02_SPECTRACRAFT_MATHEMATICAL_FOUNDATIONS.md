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

## 10. Frontier Complex-Phasor Recurrence, Rayleigh Noise-Reduction Gate & Three-Term Hull-Gated String Damping (Laws 8–10)

### 10.1 Why Log-Decibel Curvature Fails on Coupled Wood Beating & The Linear Complex-Phasor AR(3) Theorem (Law 8)

By Weinreich (1977) and Woodhouse (2021), coupling orthogonal vertical and horizontal string polarizations (or unison strings) across a finite-impedance wooden bridge splits nominal partial $m$ into two complex damped eigenmodes $(\alpha_{m,1}, \omega_{m,1})$ and $(\alpha_{m,2}, \omega_{m,2})$. After demodulating by nominal carrier phase $\Phi_m(t) = 2\pi m \int_0^t f_0(\tau)\,d\tau$, the baseband complex envelope at frame $n$ (frame period $\Delta t_f = H / f_s$) is:

$$
Z_m[n] = c_{m,1} z_{m,1}^n + c_{m,2} z_{m,2}^n, \qquad z_{m,r} = e^{(-\alpha_{m,r} + i\Delta\omega_{m,r})\Delta t_f} \in \mathbb{C}
$$

1. **Log-dB Singularity**: Whenever $|c_{m,1} z_{m,1}^n| \approx |c_{m,2} z_{m,2}^n|$ at opposing phase, $L_m[n] = 20\log_{10}|Z_m[n]| \to -\infty$, driving $|\Delta^2 L_m[n]| \to \infty$ (`160/160` false alarms).
2. **Exact Homogeneous Complex Recurrence**: Any rank-2 passive beating pair ($p=2$) or rank-3 sinusoidal expressive tremolo $Z_m[n] = c_0 z_0^n(1 + \frac{\mu}{2}e^{i\Omega n\Delta t_f} + \frac{\mu}{2}e^{-i\Omega n\Delta t_f})$ ($p=3$) is annihilated identically by a 3rd-order complex polynomial $A(q^{-1}) = 1 - a_1 q^{-1} - a_2 q^{-2} - a_3 q^{-3}$:

$$
e_{\text{AR3},m}[n] = Z_m[n] - \sum_{k=1}^{3} \hat{a}_{m,k} Z_m[n-k], \qquad R_{\text{AR3},m}[n] = \frac{\left|e_{\text{AR3},m}[n]\right|^2}{\frac{1}{W}\sum_{j \in \mathcal{W}(n)} |Z_m[j]|^2 + \epsilon_0}
$$

Fitting $\hat{\mathbf{a}}_m \in \mathbb{C}^3$ by ridge-regularized complex least squares ($\lambda_{\text{AR}} = 10^{-6}$) yields $R_{\text{AR3},m}[n] \approx 0$ across natural decay, dual-polarization wood beating, vibrato, and tremolo (`0/160` false alarms), while firing sharply ($R_{\text{AR3},m}[n] > \tau_{\text{AR3}}$ synchronously across $\ge 2$ non-nodal harmonics) on repeated digital frame/packet dropouts (`160/160` detected).

### 10.2 Scale-Free Rayleigh `7.5158 dB` Off-Harmonic Quantile Circuit-Breaker (Law 9)

For stationary zero-mean complex circular Gaussian background floor $N(k,n) \sim \mathcal{CN}(0, 2\sigma_k^2)$ on off-harmonic bins $k \notin \mathcal{M}_{\text{harm}}(n)$, the magnitude $R = |N(k,n)|$ is Rayleigh-distributed with CDF $F_R(r) = 1 - \exp(-r^2 / (2\sigma_k^2))$ and quantile function $Q_R(p) = \sigma_k \sqrt{-2\ln(1-p)}$. Taking the decibel spread between $p_2 = 0.98$ and $p_1 = 0.50$ cancels unknown local noise power $\sigma_k^2$ and smooth EQ tilt identically:

$$
\Delta_{\text{Rayleigh}}(0.98, 0.50) = 20 \log_{10}\!\left(\frac{Q_R(0.98)}{Q_R(0.50)}\right) = 10 \log_{10}\!\left(\frac{\ln(1 - 0.98)}{\ln(1 - 0.50)}\right) = 10 \log_{10}\!\left(\frac{-3.912023}{-0.693147}\right) = 7.515759\text{ dB}
$$

Under prior digital spectral-gating noise reduction (Cappé 1994), bins near the median ($P_{50}$) are crushed toward zero while isolated periodogram maxima at $P_{98}$ survive as musical-noise tonelets. Define the 80th-percentile subband quantile spread $D_{\text{NR}} = \operatorname{Quantile}_{0.80, \, b}\!\left(P_{98,b}^{\text{off}} - P_{50,b}^{\text{off}}\right)$:

* $D_{\text{NR}} \le 15.0\text{ dB}$ $\implies$ Intact stationary floor; additive off-manifold subtraction permitted.
* $D_{\text{NR}} > 15.0\text{ dB}$ $\implies$ **Prior Spectral-Gating Erosion Detected**; disable harmonic subtraction (`100%` worsened rate when active) and switch exclusively to **Time-Domain Heterodyned Phase-Coherent Modal Inpainting**:

$$
z_{\text{het},m}(t) = 2 \, \mathcal{L}_{\text{LP}, 45\text{ Hz}}\!\left\{ y^{\text{obs}}(t) \, e^{-i \Phi_m(t)} \right\}, \qquad u_{\text{lock},m}(t) = \frac{\left(|z_{\text{het},m}|^2 z_{\text{het},m}\right) \ast w_{\text{Hann}, 55\text{ ms}}}{\left|\left(|z_{\text{het},m}|^2 z_{\text{het},m}\right) \ast w_{\text{Hann}, 55\text{ ms}}\right| + \epsilon_0}
$$

$$
y_{\text{inpaint}}(t) = y^{\text{obs}}(t) + \sum_{m \in \mathcal{D}_{\text{eroded}}} \beta_{\text{NR}} \max\!\left(0, \; \hat{A}_{m,\text{passive}}(t) - |z_{\text{het},m}(t)|\right) \operatorname{Re}\!\left\{ u_{\text{lock},m}(t) e^{i\Phi_m(t)} \right\}, \qquad \beta_{\text{NR}} = 0.48
$$

### 10.3 Three-Term Air-Viscosity + Viscoelastic String Damping & Convex-Hull Leverage Shrinkage (Law 10)

Incorporating Cuesta & Valette / Ducceschi & Bilbao (2016) low-frequency Stokes air-viscosity drag alongside internal viscoelastic bending loss gives the three-term modal decay rate (producing the realistic mid-band $Q(f)$ peak between `1–4 kHz`):

$$
\alpha_m(t) = \frac{\sigma_{-1}}{f_m(t)} + \sigma_0(t) + \sigma_1(t) \, m^{1.65}, \qquad \sigma_{-1}, \sigma_0, \sigma_1 \ge 0
$$

When estimating dynamic palm/finger damping updates $(\hat{\sigma}_0(t), \hat{\sigma}_1(t))$ from surviving anchor harmonics $\mathcal{O}(t)$ with highest observed index $m_{\max,\mathcal{O}}(t) = \max \mathcal{O}(t)$, extrapolating $\hat{\sigma}_1(t)$ to $m > m_{\max,\mathcal{O}}$ amplifies estimation variance by leverage $L(m)^2 = (m / m_{\max,\mathcal{O}})^{3.30}$ (`117.34 dB` blow-up at $m=16, m_{\max,\mathcal{O}}=2$). Enforce the **Convex-Hull Leverage Shrinkage Gate**:

$$
\gamma_{\text{hull}}(m, t) = \begin{cases} 1, & m \le m_{\max,\mathcal{O}}(t) \\ \dfrac{1}{1 + \left(\left(m / m_{\max,\mathcal{O}}(t)\right)^{1.65} - 1\right)^2}, & m > m_{\max,\mathcal{O}}(t) \end{cases}
$$

$$
\hat{\alpha}_m(t) = \gamma_{\text{hull}}(m,t)\!\left(\frac{\hat{\sigma}_{-1}}{f_m(t)} + \hat{\sigma}_0(t) + \hat{\sigma}_1(t) m^{1.65}\right) + \left(1 - \gamma_{\text{hull}}(m,t)\right)\alpha_{m,\text{prior}}
$$

## 11. Multi-Note Body Tomography, Room Survival, Polyphonic Ring-Over & AI Phase-Smear Discrimination (Laws 11–14)

### 11.1 Whole-Performance Lorentzian Admittance & Two-Way Bridge Drawdown Tomography (Law 11)

Across $K \ge 8$ pitch-diverse notes $\{f_{0,k}\}_{k=1}^K$, a passive physical secondary body mode $(\Omega_b, \Gamma_b)$ exhibits world-frequency Lorentzian admittance gain **and** imposes two-way sympathetic radiation damping drawdown $\Delta\alpha_{k,m} > 0$ on primary string partials tuning near $\Omega_b$:

$$
\Lambda_b(f) = \frac{\Gamma_b^2}{(f - \Omega_b)^2 + \Gamma_b^2}, \qquad \alpha_{k,m}^{\text{coupled}} = \alpha_{k,m}^{\text{string}} + \kappa_{\text{bridge},b} \, \Lambda_b(m f_{0,k})
$$

* **Level-1 Physical Resonator Test**: World-frequency secondary peaks cluster at fixed $\Omega_b$ independent of $f_{0,k}$ and correlate with Lorentzian drive $R_{\text{Lor},b} = \operatorname{corr}_k\!\left(E_{\text{sec},b}(k), \sum_m E_{\text{str},m}(k)\Lambda_b(m f_{0,k})\right) \ge 0.78$ (rejecting `90/90` pitch-tracking or random onset-locked fake shimmers).
* **Level-2 Two-Way Mechanical Coupling vs. Static Post-EQ Test**: Regress excess primary harmonic decay $\Delta\alpha_{k,m} = \hat{\alpha}_{k,m} - \hat{\alpha}_{\text{smooth}}(m)$ against $\Lambda_b(m f_{0,k})$. A positive slope $\hat{\kappa}_{\text{bridge},b} > 0$ ($p < 0.01$) confirms a **true two-way mechanically coupled body** (`90/90`), whereas $\hat{\kappa}_{\text{bridge},b} \approx 0$ identifies a **one-way post-recording static resonant EQ filter** (`0/90` false two-way positives).

### 11.2 Step S6 Room-Miked Thermodynamic Drop-Speed Bound (Law 12)

In a reflective room with estimated reverberation time $\widehat{RT}_{60} \in [0.15, 2.5]\text{ s}$, passive diffuse acoustic energy cannot decay faster than the room's free-field thermodynamic bound. Let $L_{\text{bb}}[n]$ be short-window (`8 ms` hop) broadband active-harmonic power in dB. Flag post-microphone digital buffer/ADC/codec dropouts via:

$$
-\frac{L_{\text{bb}}[n] - L_{\text{bb}}[n-1]}{\Delta t_{\text{hop}}} > \kappa_{\text{room}} \frac{60.0}{\widehat{RT}_{60}} + \Delta_{\text{margin}}, \qquad \kappa_{\text{room}} \approx 3.2, \; \Delta_{\text{margin}} \approx 85\text{ dB/s}
$$

Prohibit spectral room-curve subtraction whenever pitch-diverse note count $K < 12$, preventing sample pluck notches $\sin(m\pi x_{p,k}/L)$ from corrupting $\hat{H}_{\text{room}}(\omega)$.

### 11.3 Staggered Polyphonic Persistent Complex-State Ring-Over Subtraction (Law 13)

When Note 1 (onset $t_1$) rings across Note 2 (onset $t_2$ with $\Delta t = t_2 - t_1 \ge 60\text{ ms}$) and harmonic $m_1 f_{0,1} \approx m_2 f_{0,2}$ collides (e.g., $2:1$ octave or $3:2$ fifth):

1. Lock Note 1's complex phasor $Z_{1,m_1}(t_2^-)$ and decay rate $\hat{\alpha}_{1,m_1}$ over clean pre-onset window $[t_1 + 25\text{ ms}, t_2 - 10\text{ ms}]$.
2. Propagate and subtract vectorially in $\mathbb{C}$ (never power subtraction $|Z_{\text{mix}}|^2 - |\hat{Z}_1|^2$):

$$
\hat{Z}_{2,m_2}(t) = Z_{\text{mix}, f_{\text{coll}}}(t) - Z_{1,m_1}(t_2^-) e^{(-\hat{\alpha}_{1,m_1} + i 2\pi m_1 \hat{f}_{0,1})(t - t_2^-)}, \qquad t \ge t_2
$$

Whenever $|\Delta t| < 60\text{ ms}$ (simultaneous chord strum), mark collided harmonics unidentifiable for individual pluck decomposition and route the polyphonic signal directly to zero-phase passive modal re-bodying (Section 14).

### 11.4 Window-Centered DTFT 2nd-Difference Cross-Harmonic Phase Locking vs. AI Phase-Smear (Law 14)

Evaluate continuous-frequency phasors strictly referenced to the **center** of symmetric window $w[j]$ ($j \in \{0, \dots, W-1\}$, eliminating integer-bin FFT phase-rounding jumps under vibrato):

$$
Z_m^{\text{cent}}(n) = \sum_{j=0}^{W-1} w[j] \, x[nH + j] \, \exp\!\left(-i 2\pi m \hat{f}_1(n) \frac{j - W/2}{f_s}\right)
$$

Form the normalized Relative Phase Shift unit phasor (Degottex 2014) and its **2nd circular time difference** $d_{2,m}(n)$:

$$
u_{\text{rel},m}(n) = \frac{Z_m^{\text{cent}}(n)}{\left|Z_m^{\text{cent}}(n)\right| + \epsilon_0} \left(\frac{\overline{Z_1^{\text{cent}}(n)}}{\left|Z_1^{\text{cent}}(n)\right| + \epsilon_0}\right)^{m}, \qquad d_{1,m}(n) = u_{\text{rel},m}(n)\overline{u_{\text{rel},m}(n-1)}, \qquad d_{2,m}(n) = d_{1,m}(n)\overline{d_{1,m}(n-1)}
$$

Outside the `[0, 45 ms]` post-onset pick-scrape guard window, memoryless tube/pedal waveshapers $y = \Psi(x)$ maintain constant $u_{\text{rel},m}$ ($d_{2,m} \equiv 1$), and slow (`0.5–2 Hz`) LFO chorus/phaser sweeps have negligible 2nd-order phase curvature ($1 - \operatorname{Re} d_{2,m}(n) \ll 10^{-2}$), whereas stochastic neural vocoder/diffusion phase jitter yields high circular roughness:

$$
\mathcal{J}_{\text{neural}}(n) = \frac{\sum_{m=2}^{M} w_{\text{SNR},m}(n)\left(1 - \operatorname{Re} d_{2,m}(n)\right)}{\sum_{m=2}^{M} w_{\text{SNR},m}(n)} > \tau_{\text{neural}}
$$

## 12. Intra-Track Self-Supervised Physics Learning & Level-Dependent Bark Sonority Corridors (Laws 15–17)

### 12.1 Sub-Masking Coherent Heterodyne Phase Extraction (Law 17)

For an attenuated harmonic $m$ buried down to $-10\text{ dB}$ below neighboring maskers over note duration $N_{\text{note}}$ samples (`+35 to +40 dB` coherent processing gain $\approx 10\log_{10} N_{\text{note}}$), test sub-masking phase survival via coherence statistic:

$$
\mathcal{C}_{\text{sub},m} = \frac{\left|\sum_{n=0}^{N_{\text{note}}-1} A_{\text{env}}[n] \, y^{\text{obs}}[n] \, e^{-i \Phi_m[n]}\right|}{\sum_{n=0}^{N_{\text{note}}-1} A_{\text{env}}[n] \, \hat{\sigma}_{\text{local},m}[n]}
$$

When $\mathcal{C}_{\text{sub},m} \ge \tau_{\text{coh}}$, lock reconstructed partial phase directly to the surviving buried trace; when an entire frequency band has zero anchors across all $K$ notes of the track, disable empirical track extrapolation and fall back to the physical spatial comb $G_m(\hat{x}_p)$.

### 12.2 Tikhonov-Regularized Intra-Track Self-Supervised Residual Learner (Law 15)

Over healthy track observations $\mathcal{A}_{\text{healthy}} = \{(k,m) : \text{SMR}_{k,m} \ge 8\text{ dB}\}$, estimate shared excitation coordinate $\hat{x}_p$, subtract baseline $G_m(\hat{x}_p)$, and solve the closed-form ridge system for note gains $\mathbf{a} \in \mathbb{R}^K$, nonlinear velocity-to-overtone bloom $\beta_{\text{vel}} \in \mathbb{R}$, and $Q$-center Lorentzian world-frequency body admittance $\mathbf{w}_{\text{body}} \in \mathbb{R}^Q$ ($\phi_q(f) = [1 + ((f - \Omega_q)/W_q)^2]^{-1}$):

$$
\left(\hat{\mathbf{a}}, \hat{\beta}_{\text{vel}}, \hat{\mathbf{w}}_{\text{body}}\right) = \arg\min_{\mathbf{a}, \beta_{\text{vel}}, \mathbf{w}_{\text{body}}} \sum_{(k,m) \in \mathcal{A}_{\text{healthy}}} \left( L_{k,m}^{\text{obs}} - G_m(\hat{x}_p) - a_k - \beta_{\text{vel}} \hat{v}_k \left(\frac{m-1}{M}\right)^{1.3} - \sum_{q=1}^{Q} w_{\text{body},q} \phi_q(m f_{0,k}) \right)^2 + \lambda_a \|\mathbf{a}\|_2^2 + \lambda_v \beta_{\text{vel}}^2 + \lambda_{\text{body}} \|\mathbf{w}_{\text{body}}\|_2^2
$$

### 12.3 Level-Dependent 24-Band Bark Occupied-Harmonic Sonority Corridor (Law 16 + Terhardt SPL Upgrade)

Partition spectrum into the 24 Zwicker Bark bands $z \in \{0, \dots, 23\}$ with edges $\{20, 100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500\}\text{ Hz}$. Incorporate Terhardt (1979) playback-level dependence so loud low-frequency maskers cast a realistic wider upward shadow:

$$
s_{\text{up}}(z', n) = \operatorname{clamp}\!\left(-11.5 + 0.07 \max\!\left(0, \; L_{\text{Bark,SPL}}(z', n) - 65.0\right), \; -11.5, \; -7.0\right)\text{ dB/Bark}
$$

$$
S_{z, z'}(n) = \begin{cases} 10^{s_{\text{up}}(z', n)\,(z - z') / 10}, & z \ge z' \\ 10^{+2.60\,(z - z')}, & z < z' \end{cases}
$$

With exponential forward temporal masking ($\tau_{\text{fwd}} = 50\text{ ms}$, $\gamma_{\text{fwd}} = e^{-\Delta t_f / \tau_{\text{fwd}}}$):

$$
E_{\text{sim}}(z,n) = 0.25 \sum_{z'=0}^{23} S_{z,z'}(n) P_{\text{Bark}}(z',n), \qquad F(z,n) = \max\!\left(E_{\text{sim}}(z,n), \; \gamma_{\text{fwd}} F(z,n-1)\right)
$$

$$
M_{\text{dB}}(z,n) = \max\!\left(\text{ATH}_{\text{dB}}(z), \; 10\log_{10}\!\left(E_{\text{sim}}(z,n) + 0.32 F(z,n) + \epsilon_0\right)\right)
$$

Define the **Occupied Articulation Band Set** $\mathcal{B}_{\text{occ}}(n) = \left\{ z \in \{9, \dots, 17\} : 10\log_{10} P_{\text{Bark}}(z,n) \ge \max_{z'} 10\log_{10} P_{\text{Bark}}(z',n) - 32.0\text{ dB} \right\}$ (`1.08–4.4 kHz` bands containing real harmonic content). Bound low/mid vector enrichment power $P_{\text{vec}}(z_m, n)$ inside the dual corridor:

$$
P_{\text{floor}}(z_m, n) = 10^{(M_{\text{dB}}(z_m, n) + 7.0)/10}, \qquad P_{\text{ceiling}}(z_m, n) = \min_{z_{\text{art}} \in \mathcal{B}_{\text{occ}}(n)} \left( \frac{\eta_{\text{clarity}} \, P_{\text{Bark}}(z_{\text{art}}, n)}{S_{z_{\text{art}}, z_m}(n)} \right), \quad \eta_{\text{clarity}} = 0.42
$$

### 13.1 Plucked-String Nonlinear Tension-Modulation Pitch-Sag (Legge & Fletcher 1984; Tolonen et al. 2000)

Large onset displacement stretches a physical wire of axial stiffness $E A$, modulating instantaneous tension $T(t)$ and fundamental pitch $f_0(t)$:

$$
T(t) = T_0 + \frac{E A}{2 L} \int_0^L \left(\frac{\partial y(x,t)}{\partial x}\right)^2 dx \implies f_0(t) = f_{0,\text{rest}} \sqrt{1 + \frac{\Delta T(t)}{T_0}} \approx f_{0,\text{rest}}\left(1 + \Delta c_{\text{onset}} e^{-2 \alpha_{\text{sag}} t}\right)
$$

producing `+8.70` to `+24.59 cents` onset pitch-sag on wooden guitars. Every modal reconstruction partial must integrate continuous instantaneous carrier phase $\Phi_m[n] = \Phi_m[n-1] + \frac{2\pi m \hat{f}_0[n] \psi_m}{f_s}$ sample-by-sample.

Compute local Phase-Locking Value $\text{PLV}_m(t) = \left| \frac{z_{\text{het},m}(t)}{|z_{\text{het},m}(t)| + \epsilon_0} \ast w_{\text{Hann}, 45\text{ ms}} \right| \in [0, 1]$ and surviving mid-harmonic anchor breathing ratio $\mathcal{B}_{\text{wood}}(t)$:

$$
g_{\text{chorus}}(m, t) = \begin{cases} 1, & m < 7 \\ \operatorname{PLV}_{\text{anchor}}(t)^3, & m \ge 7 \end{cases}, \qquad \mathcal{B}_{\text{wood}}(t) = \operatorname{clamp}\!\left(\frac{A_{\text{anchor}}^{\text{obs}}(t)}{\hat{A}_{\text{anchor}}^{\text{exp}}(t)}, \; 0.45, \; 2.20\right)
$$

Modulating reconstructed modal amplitudes by $g_{\text{chorus}}(m,t) \cdot \mathcal{B}_{\text{wood}}(t)$ transfers natural dual-polarization wooden bridge beating (`1.18–2.97 dB`) and bow/breath micro-undulation while eliminating `+7.9 to +10.7 dB` high-harmonic chorusing.

### 13.3 Dynamic Upper-Harmonic Off-Manifold De-Fizz Cutoff (Law 22)

When suppressing off-harmonic AI neural fizz on monophonic notes, set the dynamic low-pass ceiling from the highest phase-locked partial $m_{\max,\text{PLV}}(t) = \max\{m : \text{PLV}_m(t) \ge 0.55\}$ rather than a static `6.5 kHz` filter:

$$
f_{\text{defizz}}(t) = \min\!\left(0.46 f_s, \; 1.15 \, m_{\max,\text{PLV}}(t) \, \hat{f}_0(t)\right)
$$

## 14. Wild-Audio Mains-Comb Pre-Cleaning, Constructive Full-Range Vector Re-Bodying & Diffusive Mid/Side Stereo Air (Laws 19, 23 & 24.1/24.4)

In AC power transformers operating near their B-H magnetization saturation knee, symmetric core saturation ($B(-H) = -B(H)$) distorts magnetizing current into dominant **odd-order magnetic flux harmonics** $\Phi_B(t) = \sum_{k \in \{1,3,5,7,\dots\}} \Phi_k \sin(2\pi k f_{\text{grid}} t + \varphi_k)$ ($f_{\text{grid}} \in \{50, 60\}\text{ Hz}$, peaking strongly at $3 f_{\text{grid}} = 150\text{ or }180\text{ Hz}$ and $5 f_{\text{grid}} = 250\text{ or }300\text{ Hz}$), alongside rectified/magnetostrictive even harmonics ($2 f_{\text{grid}}, 4 f_{\text{grid}}$). By Faraday's law of induction, an inductive guitar pickup coil ($N_c$ turns) differentiates stray flux with respect to time, boosting harmonic $k$ by $+20\log_{10}(k)\text{ dB}$ (`+9.54 dB` at $k=3$, `+13.98 dB` at $k=5$):

$$
V_{\text{hum}}(t) = -N_c \frac{d\Phi_B(t)}{dt} = -2\pi f_{\text{grid}} N_c \sum_{k=1}^{K_g} k \, \Phi_k \cos(2\pi k f_{\text{grid}} t + \varphi_k)
$$

Consequently, notching $f_{\text{grid}}$ (`50/60 Hz`) alone leaves $3 f_{\text{grid}}$ (`150/180 Hz`, often `10–15 dB` louder than $f_{\text{grid}}$) exposed to low-body warmth shelves. Before constructing any low-mid body shelf, apply the **Zero-Phase Mains-Comb & Dynamic Sub-$f_0$ Pre-Cleaner** to form $x_{\text{clean}}[n]$:

1. **Grid Fundamental & Odd/Even Harmonic Comb Notches**: Estimate $f_{\text{grid}} \in [49.5, 50.5] \cup [59.5, 60.5]\text{ Hz}$ from quiet/tail frames and cascade zero-phase IIR notches $\mathcal{N}_{k f_{\text{grid}}, Q_k}$ across $k \in \{1, 2, 3, 4, 5, 6, 7\}$ (with wider $Q_3 \in [18, 22]$ around $3 f_{\text{grid}}$ to capture transformer modulation sidebands, skipping any $k f_{\text{grid}}$ within $\pm 6\%$ of an active note fundamental $\hat{f}_0(t)$).
2. **Instantaneous-$f_0$-Gated Sub-Fundamental Floor Filter**: Because a monophonic note of instantaneous fundamental $\hat{f}_0(t)$ radiates zero string partials below $\hat{f}_0(t)$, crossfade a zero-phase 4th-order Butterworth high-pass filter set at $f_{\text{sub}}(t) = 0.74 \, \hat{f}_{0,\min}(t)$ across active phrase segments:

$$
x_{\text{clean}}[n] = \left(1 - w_{\text{sub}}[n]\right) \mathcal{H}_{\text{HP4}, \, 0.74 f_{0,\text{global-min}}}\!\left\{\mathcal{N}_{\text{comb}}\{x_{\text{raw}}\}\right\}[n] + w_{\text{sub}}[n] \, \mathcal{H}_{\text{HP4}, \, 0.74 \hat{f}_0[n]}\!\left\{\mathcal{N}_{\text{comb}}\{x_{\text{raw}}\}\right\}[n]
$$

3. **Base-Path Anti-Boxiness Relief**: Apply gentle zero-phase `380–570 Hz` boxiness relief ($\gamma_{\text{box}} \in [0.15, 0.22]$, `~ -1.5 dB`) directly to $x_{\text{clean}}[n]$ prior to tail healing ($x_{\text{open}}[n] = x_{\text{clean}}[n] - \gamma_{\text{box}} \mathcal{H}_{\text{BP2}, 380\text{–}570}\{x_{\text{clean}}\}[n]$) so low-mid closet congestion is relieved without carving a negative phase notch into the soloed vector layer.

**Theorem (Prohibition of Anti-Noise in Soloable Vector Layers — Law 24.4)**: Suppose a degraded raw track is $x_{\text{raw}}[n] = s[n] + \eta_{\text{gate}}[n]$ and its healed base is $x_{\text{healed}}[n] \approx s[n]$. If an engine defines an additive vector layer as $\tilde{v}[n] = v_{\text{mid}}[n] + (x_{\text{healed}}[n] - x_{\text{raw}}[n])$ so that $x_{\text{raw}}[n] + \tilde{v}[n] = x_{\text{healed}}[n] + v_{\text{mid}}[n]$, then **soloing the vector layer** outputs $\tilde{v}[n] = v_{\text{mid}}[n] - \eta_{\text{gate}}[n]$, playing the phase-inverted hum and post-gate noise bursts $-\eta_{\text{gate}}[n]$ aloud (`-54.7 dB` rebound)!

Therefore, SpectraCraft enforces **strict orthogonal separation** between **Stage A (`BaseCleanHealMask`: $x_{\text{raw}} \mapsto x_{\text{healed}}$)** and **Stage B (`VectorSonorityLayer`: $x_{\text{healed}} \mapsto \mathbf{V}_{\text{stereo}}$)**:

$$
\mathbf{Y}_{\text{stereo}}[n] = \begin{bmatrix} L[n] \\ R[n] \end{bmatrix} = \begin{bmatrix} x_{\text{healed}}[n] \\ x_{\text{healed}}[n] \end{bmatrix} + g_{\text{vec}} \begin{bmatrix} v_{\text{mid}}[n] + v_{\text{side}}[n] \\ v_{\text{mid}}[n] - v_{\text{side}}[n] \end{bmatrix}
$$

Construct $v_{\text{mid}}[n]$ strictly from **positive-weight zero-phase first-order (`Q <= 0.707`) full-range shelves** driven directly by $x_{\text{healed}}[n]$ (zero pitch-tracked synth oscillators, zero pure-sine drawbars, zero fundamental-starved 1979 high-pass exciter sidechains):

$$
C_{\text{trans}}[n] = \operatorname{clamp}\!\left(\frac{P_{12\text{ms}}[n] / (P_{96\text{ms}}[n] + \epsilon_0) - 1.35}{2.5}, \; 0, \; 1\right), \qquad G_{\text{bloom}}[n] = 1.0 - 0.45 \, \mathcal{L}_{\text{LP}, 14\text{ Hz}}\!\left\{C_{\text{trans}}[n]\right\}
$$

$$
D_{\text{vel}}[n] = \operatorname{clamp}\!\left(\left(\frac{\sqrt{P_{96\text{ms}}[n]}}{\operatorname{RMS}(x_{\text{healed}}) + \epsilon_0}\right)^{0.28}, \; 0.75, \; 1.42\right)
$$

$$
v_{\text{mid}}[n] = \gamma_{\text{corridor}} \left( w_{\text{body}} \, G_{\text{bloom}}[n] \, D_{\text{vel}}[n] \, \mathcal{H}_{\text{LP1}, 520}\{x_{\text{healed}}\}[n] + w_{\text{dir}} \, x_{\text{healed}}[n] + w_{\text{pres}} \, D_{\text{vel}}[n] \, \mathcal{H}_{\text{HP1}, 1950}\{x_{\text{healed}}\}[n] + w_{\text{silk}} \, G_{\text{silk}}[n] \, \mathcal{S}_{\text{silk}, 4.8\text{–}11.5\text{k}}\{x_{\text{healed}}\}[n] \right)
$$

where $w_{\text{body}}, w_{\text{dir}}, w_{\text{pres}}, w_{\text{silk}} > 0$ and $G_{\text{silk}}[n] = \operatorname{clamp}\!\left((\sqrt{P_{96\text{ms}}[n]}/\operatorname{RMS}(x_{\text{healed}}) - 0.025)/0.12, 0, 1\right)$ mutes nonlinear harmonic excitation cleanly to zero in silent decay tails. This guarantees $\operatorname{corr}(x_{\text{healed}}, v_{\text{mid}}) \ge 0.95$ (`0.9863` verified on real electric lead guitar) and full `200–600 Hz` fundamental body (`-31.6 dB` soloed vs. `-35.3 dB` presence) with zero tin-can resonance.

High-pass $x_{\text{healed}}[n] + 0.5 v_{\text{mid}}[n]$ above $f_{\text{side}} = 340\text{ Hz}$, sum prime-spaced early room taps $(\tau_1, \tau_2, \tau_3) = (11.3, 17.9, 26.3)\text{ ms}$ with alternating polarity $(\eta_1, \eta_2, \eta_3) = (+0.58, -0.46, +0.32)$, and pass through a 4-stage unity-gain Schroeder/Gerzon all-pass cascade ($H_{\text{AP},k}(z) = \frac{-g_k + z^{-D_k}}{1 - g_k z^{-D_k}}$, $|H_{\text{AP},k}(e^{i\omega})| \equiv 1$, $D_k \in \{113, 179, 251, 347\}$ samples at `44.1 kHz`, $|g_k| \in [0.48, 0.55]$):

$$
v_{\text{side}}[n] = g_{\text{stereo}} \, w_{\text{release}}[n] \left(\mathcal{A}_{\text{AP},4} \circ \mathcal{A}_{\text{AP},3} \circ \mathcal{A}_{\text{AP},2} \circ \mathcal{A}_{\text{AP},1}\right)\!\left\{ \sum_{r=1}^{3} \eta_r \, \mathcal{H}_{\text{HP2}, 340}\{x_{\text{healed}} + 0.5 v_{\text{mid}}\}[n - \lfloor \tau_r f_s \rfloor] \right\}
$$

Electrical mono summing yields $\frac{1}{2}(L[n] + R[n]) = x_{\text{healed}}[n] + g_{\text{vec}} v_{\text{mid}}[n]$ (`5.55e-17` machine-precision Side cancellation, zero mono comb notches), while 4-stage all-pass phase dispersion prevents single-ear headphone comb fatigue (Kendall 1995; Gerzon 1992).

## 15. Pre-Knee Multi-Harmonic Organic `Capture-Tail` Extrapolation & Auditory Stream Fusion (Laws 18 & 24.2–24.3)

### 15.1 Why Post-Knee Extrapolation Segregates Into a Non-Guitar Electronic Hum

When a hardware noise gate or downward expander truncates a decaying note around cutoff time $t_{\text{cut}}$:

1. **Threshold-Knee Overtone Choking**: Across `[t_{\text{cut}} - 250\text{ ms}, t_{\text{cut}}]`, downward gain expansion attenuates quieter upper harmonics ($m \ge 2$) `20–35 dB` below natural string ratios before snapping fundamental $f_0$ shut. Sampling modal amplitudes at $t_{\text{cut}}^-$ locks onto a `99.5%`-pure single sinusoid (violating Kauppinen & Roth 2002 / Esquef & Välimäki 2003 pre-disturbance clean-context anchoring).
2. **Auditory Stream Segregation (Bregman 1990; McAdams 1989; Grey & Moorer 1977)**: A pure stationary sinusoid ($\Delta f_0(t) \equiv 0$, zero dual-polarization beating, zero multi-harmonic spectral centroid decay) hanging in a `-135 dB` digital vacuum for `> 1.5 s` splits perceptually from the preceding guitar note into a separate auditory stream heard as an artificial electronic test-tone hum.

### 15.2 Pre-Knee Lookback Dual-Polarization & Quadratic Phrase-Release Extrapolation Law

Upon detecting an abrupt noise-gate chop at $t_{\text{cut}}$ ($> 18\text{ dB}$ drop in $< 30\text{ ms}$ following sustained harmonic $\text{PLV} \ge 0.78$), step back **ahead of the gate knee** to clean anchor time $t_{\text{hand}} = t_{\text{cut}} - \Delta t_{\text{pre}}$ ($\Delta t_{\text{pre}} \in [200, 350]\text{ ms}$) and extract complex harmonic phasors $\{Z_m(t_{\text{hand}})\}_{m=1}^{M_{\text{tail}}}$ ($M_{\text{tail}} = 6$, enforcing minimum natural string overtone floor $|Z_m| \ge \rho_{m,\min}|Z_1|$ locked to measured phase $\theta_m = \arg Z_m(t_{\text{hand}})$).

For $\tau = t - t_{\text{hand}} \ge 0$, propagate **two coupled bridge polarizations** ($A, B$ with weights $\eta_A = 0.75, \eta_B = 0.25$ and bridge polarization split $\Delta c_{\text{pol}} \approx +0.60\text{ cents}$, Weinreich 1977), **natural downward wire-tension pitch relaxation** ($\Delta c_{\text{relax}}(\tau) = -c_{\text{rel}}(1 - e^{-\tau/\tau_{\text{rel}}})$, $c_{\text{rel}} \in [3.5, 5.5]\text{ cents}$) plus decaying human micro-vibrato, **viscoelastic overtone rolloff** ($\alpha_{m,p} = \alpha_{1,p}(1 + \kappa_p (m-1)^{1.30})$), and **quadratic guitarist end-of-phrase release damping** ($\beta_{\text{rel}} \tau^2$, $\beta_{\text{rel}} \in [1.4, 2.6]\text{ s}^{-2}$, bringing the resolved note smoothly below $-79\text{ dBFS}$ within `1.1–1.5 s` rather than droning indefinitely):

$$
\Delta c_A(\tau) = -c_{\text{rel}}\!\left(1 - e^{-\tau/\tau_{\text{rel}}}\right) + c_{\text{vib}} e^{-\tau/\tau_{\text{vib}}} \sin(2\pi f_{\text{vib}}\tau), \qquad \Delta c_B(\tau) = \Delta c_A(\tau) + \Delta c_{\text{pol}}
$$

$$
\Phi_p(\tau) = 2\pi \hat{f}_0(t_{\text{hand}}) \int_0^\tau 2^{\Delta c_p(u)/1200}\,du, \qquad p \in \{A, B\}
$$

$$
s_{\text{organic-tail}}(\tau) = w_{\text{release}}(\tau) \sum_{m=1}^{M_{\text{tail}}} A_m(t_{\text{hand}}) \left[ \eta_A e^{-\alpha_{m,A}\tau - \beta_{\text{rel}}\tau^2} \cos\!\left(\theta_m + m\psi_m \Phi_A(\tau)\right) + \eta_B e^{-\alpha_{m,B}\tau - 0.85\beta_{\text{rel}}\tau^2} \cos\!\left(\theta_m + m\psi_m \Phi_B(\tau)\right) \right]
$$

Crossfade $x_{\text{open}}(t)$ into $s_{\text{organic-tail}}(t - t_{\text{hand}})$ over $W_{\text{xf}} = 110\text{ ms}$ via raised-cosine weight $w_{\text{xf}}(\tau) = \frac{1}{2}(1 - \cos(\pi \min(1, \tau/W_{\text{xf}})))$, completely muting raw post-gate mains hum and noise bursts for $t \ge t_{\text{hand}} + W_{\text{xf}}$:

$$
x_{\text{healed}}(t) = \begin{cases} x_{\text{open}}(t), & t < t_{\text{hand}} \\ \left(1 - w_{\text{xf}}(t - t_{\text{hand}})\right) x_{\text{open}}(t) + w_{\text{xf}}(t - t_{\text{hand}}) \, s_{\text{organic-tail}}(t - t_{\text{hand}}), & t \ge t_{\text{hand}} \end{cases}
$$

## 16. Automated 7-Gate `spectracraft-qa` Perceptual Guardrails & Peer-Reviewed Reference Ledger

### 16.1 Seven Mandatory `spectracraft-qa audit-vector-layer` Inequalities

Every rendered tuple $(x_{\text{raw}}, x_{\text{healed}}, \mathbf{Y}_{\text{stereo}}, \mathbf{V}_{\text{layer}})$ must satisfy all seven inequalities in CI and production export:

1. **Gate 1 — Anti-Tin-Can Full-Range Self-Sufficiency Gate (Law 23)**:

   $$
   E_{\text{dB}}(v_{\text{mid}}, 200\text{–}600\text{ Hz}) - E_{\text{dB}}(v_{\text{mid}}, 1400\text{–}4500\text{ Hz}) \ge -8.0\text{ dB} \qquad \left(\text{whenever } E_{\text{dB}}(x_{\text{healed}}, 200\text{–}600\text{ Hz}) > -45\text{ dBFS}\right)
   $$
2. **Gate 2 — Smooth Shelf / Anti-Resonant-Ring Gate (Law 23)**: For effective layer transfer $H_{\text{eff}}(f) = 10\log_{10}\!\left(\frac{P_{v_{\text{mid}}}(f) + \epsilon_0}{P_{x_{\text{healed}}}(f) + \epsilon_0}\right)$ and its 1-octave smoothed trend $\bar{H}_{1\text{oct}}(f)$:

   $$
   \max_{f \in [300, 6000]\text{ Hz}} \left( H_{\text{eff}}(f) - \bar{H}_{1\text{oct}}(f) \right) \le 4.5\text{ dB}
   $$
3. **Gate 3 — Exact Mono Downmix & Constructive Coupling Gate (Laws 19 & 24.4)**:

   $$
   \max_n \left| \frac{L[n] + R[n]}{2} - \left(x_{\text{healed}}[n] + g_{\text{vec}}v_{\text{mid}}[n]\right) \right| \le 10^{-12}, \qquad \operatorname{corr}\!\left(x_{\text{healed}}, v_{\text{mid}}\right) \ge 0.90
   $$
4. **Gate 4 — Sample-Level Click & Silent-Tail Boundary Continuity Gate (Law 18)**:

   $$
   \max_n \left|\Delta^2 L[n]\right| \le 1.15 \max_n \left|\Delta^2 x_{\text{raw}}[n]\right|, \qquad 20\log_{10}\operatorname{RMS}\!\left(\mathbf{Y}_{\text{stereo}}[\text{final } 35\text{ ms}]\right) \le -75.0\text{ dBFS}
   $$
5. **Gate 5 — Honest Loudness-Matched Main-Body A/B Gate (Law 19)**:

   $$
   \left| 20\log_{10}\operatorname{RMS}\!\left(\frac{L + R}{2}\Big|_{\text{body}}\right) - 20\log_{10}\operatorname{RMS}\!\left(x_{\text{raw}}\big|_{\text{body}}\right) \right| \le 0.25\text{ dB}
   $$
6. **Gate 6 — Zero Odd/Even Mains-Transformer Hum Survival Gate (Law 24.1)**: Across decay and tail segments ($t \ge t_{\text{final-note}}$), for all power-grid harmonics $k f_{\text{grid}}$ ($k \in \{1, \dots, 7\}$, including $3 f_{\text{grid}} = 150/180\text{ Hz}$) satisfying $k f_{\text{grid}} < 0.78 \hat{f}_0(t)$:

   $$
   \max_{k : \, k f_{\text{grid}} < 0.78 \hat{f}_0} E_{\text{dB}}\!\left(\frac{L + R}{2}, \, k f_{\text{grid}} \pm 6\text{ Hz}\right) \le -90.0\text{ dBFS}, \qquad \max_{k : \, k f_{\text{grid}} < 0.78 \hat{f}_0} E_{\text{dB}}\!\left(v_{\text{mid}}, \, k f_{\text{grid}} \pm 6\text{ Hz}\right) \le -95.0\text{ dBFS}
   $$
7. **Gate 7 — Anti-Sine-Drone Stream-Fusion & Monotonic Solo-Tail Decay Gate (Law 24.2–24.4)**: Across any healed `capture-tail` while fundamental level exceeds $-45\text{ dBFS}$, and across consecutive `250 ms` tail windows $\{W_q\}$ of soloed $v_{\text{mid}}$:

   $$
   E_{\text{dB}}(2\hat{f}_0\text{–}4\hat{f}_0) - E_{\text{dB}}(\hat{f}_0) \ge -24.0\text{ dB}, \qquad \operatorname{SD}_{\text{cents}}\!\left(\hat{f}_0(t)\right) \ge 0.35\text{ cents}, \qquad \operatorname{RMS}_{\text{dB}}\!\left(v_{\text{mid}}[W_{q+1}]\right) - \operatorname{RMS}_{\text{dB}}\!\left(v_{\text{mid}}[W_q]\right) \le +0.5\text{ dB}
   $$

### 16.2 Peer-Reviewed Scientific Bibliography Backing SpectraCraft v3.1

* **Coupled String Polarizations & Double Decay**: G. Weinreich (1977), "Coupled piano strings," *J. Acoust. Soc. Am.* 62(6): 1474–1484 ([AIP](https://pubs.aip.org/asa/jasa/article/62/6/1474/744524/Coupled-piano-strings)); C. E. Gough (1981), *Acustica* 49(2): 124–141 ([Acoustics Today 2016](https://acousticstoday.org/wp-content/uploads/2016/06/Gough.pdf)); J. Woodhouse (2021), "A necessary condition for double-decay envelopes in stringed instruments," *JASA* 150: 4375–4384 ([Euphonics §7.3](https://euphonics.org/7-3-multiple-strings-and-double-decays/)).
* **Nonlinear Pluck Tension Pitch-Sag**: K. A. Legge & N. H. Fletcher (1984), *JASA* 76(1): 5–12 ([AIP](https://pubs.aip.org/asa/jasa/article/76/1/5/786565/Nonlinear-generation-of-missing-modes-on-a)); T. Tolonen, V. Välimäki & M. Karjalainen (2000), *IEEE TSAP* 8(3): 300–310 ([Aaltodoc](https://aaltodoc.aalto.fi/bitstreams/c2cca37f-c7f8-4401-a508-1b85a4d85435/download)); H. Järveläinen & V. Välimäki (2001), *Proc. ICMC* ([Aaltodoc](https://aaltodoc.aalto.fi/bitstreams/2bba5668-0896-4f8e-8185-76b21414948e/download)).
* **Bridge Hill, Two-Way Impedance & Orchestral Formants**: J. Woodhouse (2005), "On the 'bridge hill' of the violin," *Acta Acustica* 91: 155–165 ([ResearchGate](https://www.researchgate.net/publication/228632416_On_the_bridge_hill_of_the_violin)); G. Bissinger (2006), "The violin bridge as filter," *JASA* 120(1): 482–491 ([AIP](https://pubs.aip.org/asa/jasa/article/120/1/482/539481/The-violin-bridge-as-filter)); B. Bank et al. (2003) ([PDF](https://cdn.docs.univr.it/documenti/ArticoloRivista/allegato/allegato235335.pdf)); J. Meyer (2009), *Acoustics and the Performance of Music*, Springer.
* **Passive `O(N)` Sherman–Morrison Solvers & Three-Term String Damping**: S. Bilbao, M. Ducceschi & F. Zama (2023), *J. Comput. Phys.* 472: 111697 ([ResearchGate](https://www.researchgate.net/publication/364457845_Explicit_exactly_energy-conserving_methods_for_Hamiltonian_systems)); M. Ducceschi (2024) ([ResearchGate](https://www.researchgate.net/publication/381313259_Fast_simulation_of_the_Kirchhoff-Carrier_string_with_an_energy-storing_boundary_condition_using_a_Scalar_Auxiliary_Variable_approach)); M. Ducceschi & S. Bilbao (2016) ([ResearchGate](https://www.researchgate.net/publication/307858378_Improved_frequency-dependent_damping_for_time_domain_modelling_of_linear_string_vibration)).
* **Rayleigh Musical-Noise Physics, Pre-Knee Audio Extrapolation & Local Audio Inpainting**: O. Cappé (1994), *IEEE TSAP* 2(2): 345–349 ([ENS PDF](https://www.di.ens.fr/olivier.cappe/Publications/Self-archive/ephma94.pdf)); R. Martin (2001), *IEEE TSAP* 9(5): 504–512; I. Kauppinen & J. Kauppinen (2002), "Reconstruction method for missing or damaged long portions in audio signal," *JAES* 50(7/8): 594–602; I. Kauppinen & K. Roth (2002), "Audio signal extrapolation — Theory and applications," *Proc. DAFx-02*, pp. 105–110 ([arXiv review](https://www.arxiv.org/pdf/2403.04433v1)); P. A. A. Esquef, V. Välimäki, K. Roth & I. Kauppinen (2003), *Proc. DAFx-03*; A. Adler et al. (2012), "Audio Inpainting," *IEEE TASLP* 20(3): 922–932 ([Inria HAL](https://inria.hal.science/inria-00577079/en)); M. Lagrange, S. Marchand & J.-B. Rault (2005), *JAES* 53(10): 891–905; E. Moliner & V. Välimäki (2025), *CQT-Diff+* ([arXiv:2305.15266v3](https://arxiv.org/html/2305.15266v3)).
* **Auditory Scene Analysis, Spectral Fusion & Transformer Odd-Harmonic Saturation**: A. S. Bregman (1990), *Auditory Scene Analysis: The Perceptual Organization of Sound*, MIT Press; S. McAdams (1989), "Segregation of concurrent sounds: Effects of frequency modulation coherence," *JASA* 86(6): 2148–2159; J. M. Grey & J. A. Moorer (1977), "Perceptual evaluations of synthesized musical instrument tones," *JASA* 62(2): 454–462 ([AIP](https://pubs.aip.org/asa/jasa/article/62/2/454/752886/Perceptual-evaluations-of-synthesized-musical)); ABS Guidance Notes on *Control of Harmonics in Electrical Power Systems* (3rd-harmonic `150/180 Hz` transformer core saturation).
* **Psychoacoustic Masking, Exciters & Diffusive Mid/Side Stereo**: M. R. Schroeder, B. S. Atal & J. L. Hall (1979), *JASA* 66(6): 1647–1652; E. Zwicker & H. Fastl (1999), *Psychoacoustics*, Springer; Aphex U.S. Patent `4,150,253` (*[JASA](https://pubs.aip.org/asa/jasa/article-pdf/66/3/940/11940829/940_2_online.pdf)*[ 1979](https://pubs.aip.org/asa/jasa/article-pdf/66/3/940/11940829/940_2_online.pdf)); E. Larsen & R. M. Aarts (2004), *Audio Bandwidth Extension*, Wiley; M. A. Gerzon (1992), *AES 93rd Conv.* / *JAES* 40(7/8) ([Csound Journal](https://csoundjournal.com/issue14/PseudoStereo.html)); G. S. Kendall (1995), *Computer Music Journal* 19(4): 71–87 ([ResearchGate](https://www.researchgate.net/publication/240294548_The_Decorrelation_of_Audio_Signals_and_Its_Impact_on_Spatial_Imagery)).
* **DDSP Failure Modes, Cross-Harmonic Phase & Single-Track Priors**: J. Engel et al. (2020), *ICLR* ([arXiv:2001.04643](https://arxiv.org/abs/2001.04643)); B. Hayes, C. Saitis & G. Fazekas (2024), *Frontiers in Signal Processing* ([Full Text](https://www.frontiersin.org/journals/signal-processing/articles/10.3389/frsip.2023.1284100/full)); *Differentiable HpN BWE* ([arXiv:2311.07363v3](https://arxiv.org/html/2311.07363v3)); G. Degottex & D. Erro (2014), *Interspeech* ([ISCA PDF](https://www.isca-archive.org/interspeech_2014/degottex14b_interspeech.pdf)); Y. Tian et al. (2019), *Deep Audio Prior* ([arXiv:1912.10292](https://arxiv.org/abs/1912.10292)); N. Yang et al. (Nov 2026), *Survey of Advancing Audio Super-Resolution and Bandwidth Extension* ([arXiv:2605.16681v3](https://arxiv.org/html/2605.16681v3)).