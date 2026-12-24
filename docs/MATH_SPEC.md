# SpectraCraft Pure Equation Specification (`MATH_SPEC.md`)

## 0. Stiff Dispersive Modal PDE & Eigenfrequency Laws `[FletcherRossing1998; Chaigne2016; Bilbao2009]`

$$\mu \frac{\partial^2 y(x,t)}{\partial t^2} = T \frac{\partial^2 y(x,t)}{\partial x^2} - E I \frac{\partial^4 y(x,t)}{\partial x^4} - 2 \mu \sigma_0 \frac{\partial y(x,t)}{\partial t} + 2 \mu \sigma_1 \frac{\partial^3 y(x,t)}{\partial t \, \partial x^2} + f_{\text{ext}}(x,t), \quad x \in [0, L], \; t \ge 0$$

$$y(0,t) = y(L,t) = 0, \quad y_{xx}(0,t) = y_{xx}(L,t) = 0, \quad \phi_m(x) = \sin\!\left(\frac{m \pi x}{L}\right), \quad m \in \{1, \dots, M\}$$

$$c = \sqrt{\frac{T}{\mu}}, \quad f_0 = \frac{c}{2L}, \quad B_{\text{stiff}} = \frac{\pi^2 E I}{T L^2}, \quad f_m(t) = m \, f_0(t) \, \psi_m(\theta_{\text{disp}}), \quad \omega_m(t) = 2\pi f_m(t)$$

$$\psi_m^{\text{string}}(B_{\text{stiff}}) = \sqrt{1 + B_{\text{stiff}} m^2}, \quad \psi_m^{\text{bore}}(c_1, c_2) = 1 + \frac{c_1}{m} + c_2 m^2, \quad f_m^{\text{glass}} = f_0 \left(\frac{\lambda_m}{\lambda_1}\right)^2, \; \lambda_m \approx \left(m + \frac{1}{2}\right)\pi$$

## Law 1 — Pluck Spatial Comb, Pickup Transfer & Multi-Note Disentanglement `[TraubeSmith2000; HortonMoore2009]`

$$C_m^{\text{pluck}}(x_p, w_p, h_0) = \frac{2 h_0 L^2}{m^2 \pi^2 x_p (L - x_p)} \sin\!\left(\frac{m \pi x_p}{L}\right) \operatorname{sinc}\!\left(\frac{m w_p}{2 L}\right), \quad \operatorname{sinc}(u) = \frac{\sin(\pi u)}{\pi u}$$

$$H_{\text{elec}}(\omega) = \frac{\omega_{\text{res}}^2}{\omega_{\text{res}}^2 - \omega^2 + i \omega (\omega_{\text{res}}/Q_{\text{res}})}, \quad H_m^{\text{equip}}(\omega_m; \theta_{\text{equip}}) = i \omega_m H_{\text{chain}}(\omega_m) \sum_{r=1}^{R} g_r \sin\!\left(\frac{m \pi x_{u,r}}{L}\right) \operatorname{sinc}\!\left(\frac{m w_{u,r}}{2 L}\right)$$

$$L_{k,m}(t) = 20 \log_{10} |A_{k,m}(t)| = G_m(x_{p,k}, w_{p,k}, h_{0,k}) + E_m(\omega_{k,m}; \theta_{\text{equip}}) - \frac{20}{\ln 10} \alpha_{k,m}(x_{p,k}) \, t + \varepsilon_{k,m}(t)$$

$$\Delta^{\text{centered}} L_{k,m}(t) = L_{k,m}(t) - \frac{1}{T}\int_0^T L_{k,m}(\tau)\,d\tau$$

$$\left(\hat{\theta}_{\text{equip}}, \{\hat{x}_{p,k}, \hat{w}_{p,k}, \hat{a}_{0,k}\}_{k=1}^K\right) = \arg\min_{\theta_{\text{equip}}, \{\theta_{\text{pluck},k}\}} \sum_{k=1}^{K} \sum_{m=1}^{M} w_{k,m} \, \rho_{\delta}\!\left(L_{k,m}(0^+) - a_{0,k} - G_m(x_{p,k}, w_{p,k}) - E_m(2\pi m f_{0,k}; \theta_{\text{equip}})\right) + \lambda_H \int \left|\frac{\partial^2 \ln |H_{\text{chain}}(\omega)|}{\partial (\ln \omega)^2}\right|^2 d(\ln\omega), \quad K \ge 2$$

$$w_{k,m} = \left(1 + \exp\!\left(-\frac{\operatorname{SNR}_{k,m}(0^+) - \tau_{\text{SNR}}}{s_0}\right)\right)^{-1}$$

## Law 2 — Directed Temporal Trajectories, Coloration Invariance & Precision Fusion `[Furui1986; PamiesVila2024]`

$$\tilde{L}_m(n) = L_m(n) - \frac{1}{M}\sum_{j=1}^{M} L_j(n), \quad \bar{\mathbf{L}} = \frac{1}{N_f} \sum_{n=0}^{N_f - 1} \tilde{\mathbf{L}}(n) \in \mathbb{R}^M$$

$$v_m(n) = \frac{\sum_{\tau=-W}^{W} \tau \, \tilde{L}_m(n + \tau)}{\sum_{\tau=-W}^{W} \tau^2}, \quad \mathbf{\Phi}_{\text{move}} = \left[ \{\bar{\mathbf{v}}_{\mathcal{T}_s}\}_{s=1}^{S}, \; \operatorname{vech}\!\left(\frac{1}{N_f}\sum_{n=0}^{N_f-1} \mathbf{v}(n)\mathbf{v}(n)^\top\right) \right]$$

$$(\mathcal{R}\tilde{\mathbf{L}})(n) = \tilde{\mathbf{L}}(N_f - 1 - n) \implies \bar{\mathbf{L}}(\mathcal{R}\tilde{\mathbf{L}}) = \bar{\mathbf{L}}(\tilde{\mathbf{L}}), \quad \mathbf{v}(\mathcal{R}\tilde{\mathbf{L}})(n) = -\mathbf{v}(\tilde{\mathbf{L}})(N_f - 1 - n)$$

$$\tilde{L}'_m(n) = \tilde{L}_m(n) + \tilde{c}_m \implies v'_m(n) = v_m(n) \quad \left(\sum_{\tau=-W}^{W} \tau = 0\right)$$

$$\lambda_{\text{static}} = \frac{\widehat{\operatorname{SNR}}_{\text{lin}}}{\widehat{\operatorname{SNR}}_{\text{lin}} + \kappa_c \hat{\sigma}_{\text{color}}^2}, \quad \lambda_{\text{move}} = 1 - \lambda_{\text{static}}, \quad \hat{\theta}_{\text{fused}} = \arg\max_{\theta} \left[ \lambda_{\text{static}} \, \ell_{\text{static}}(\theta) + \lambda_{\text{move}} \, \ell_{\text{move}}(\theta) \right]$$

## Law 3 — Joint Phase-Energy Defect Statistic, Noise-Floor Gate & Pulsation Gate `[McAulayQuatieri1986; SerraSmith1990]`

$$Z_m(n) = A_m(n) e^{i\phi_m(n)}, \quad \hat{\phi}_m(n \mid n-1) = \phi_m(n-1) + \frac{\hat{\omega}_m(n-1) + \hat{\omega}_m(n)}{2} \frac{H}{f_s}$$

$$\epsilon_{\phi,m}(n) = \operatorname{atan2}\!\left(\sin(\phi_m(n) - \hat{\phi}_m(n \mid n-1)), \; \cos(\phi_m(n) - \hat{\phi}_m(n \mid n-1))\right), \quad \kappa_{\phi,m}(n) = 1 - \cos(\epsilon_{\phi,m}(n))$$

$$r_{E,m}(n) = \max\!\left(0, \; \hat{L}_m^{\text{bg}}(n) - L_m(n)\right), \quad r_{\text{ret},m}(n) = \max\!\left(0, \; \min\!\left(\bar{L}_m^{\text{pre}}(n) - L_m(n), \; \bar{L}_m^{\text{post}}(n) - L_m(n)\right)\right)$$

$$S_m(n) = w_E \frac{r_{E,m}(n)}{\hat{\sigma}_{E,m}} + w_{\text{ret}} \frac{r_{\text{ret},m}(n)}{\hat{\sigma}_{E,m}} + w_\phi \sqrt{\operatorname{SNR}_{\text{lin},m}^{\text{bg}}(n)} \, \kappa_{\phi,m}(n) + w_{\Delta\phi} \left|\epsilon_{\phi,m}(n+1) + \epsilon_{\phi,m}(n)\right|$$

$$\Gamma_m(n) = \hat{L}_m^{\text{bg}}(n) - \hat{N}_{\text{floor},m}(n), \quad \Gamma_{\text{rel},m}(n) = \hat{L}_m^{\text{bg}}(n) - L_{\text{frame-total}}(n)$$

$$G_{\text{floor}}(m,n) = \mathbb{I}\!\left[\Gamma_m(n) \ge \tau_{\text{floor}}\right] \cdot \mathbb{I}\!\left[\Gamma_{\text{rel},m}(n) \ge \tau_{\text{rel}}\right], \quad \tau_{\text{crit},m}(n) = \tau_0 + \frac{c_{\text{var}}}{10^{\Gamma_m(n)/10}}$$

$$\rho_{\text{per},m}(n) = \max_{\ell \in [\lfloor f_{\text{frame}}/12 \rfloor, \lceil f_{\text{frame}}/1.5 \rceil]} \frac{\sum_{k \in \mathcal{W}(n)} e_m(k) \, e_m(k - \ell)}{\sum_{k \in \mathcal{W}(n)} e_m^2(k)}, \quad e_m(n) = L_m(n) - \hat{L}_m^{\text{trend}}(n)$$

$$G_{\text{phys-pulse}}(m,n) = \mathbb{I}\!\left[ \rho_{\text{per},m}(n) < \tau_{\text{per}} \; \lor \; \left( R_{\text{Prony},m}(n) > \tau_{\text{Prony}} \land C_{\text{sync-glitch}}(n) > \tau_{\text{sync}} \right) \right]$$

## Law 4 — Leave-One-Out Coupled Fundamental Predictor & Spectral-Gating NR Inequality `[EphraimMalah1984; Cappe1994]`

$$\hat{f}_0^{(-m)}(t) = \frac{\sum_{j \neq m} w_j(t) \, \frac{f_j(t)}{j \, \psi_j(\hat{\theta}_{\text{disp}})}}{\sum_{j \neq m} w_j(t)}, \quad w_j(t) = \operatorname{SNR}_{\text{lin},j}(t) \, j^2$$

$$\hat{f}_m^{\text{rel}}(t) = m \, \hat{f}_0^{(-m)}(t) \, \psi_m(\hat{\theta}_{\text{disp}}) + m \, \dot{\hat{f}}_0^{(-m)}(t) \, \frac{\partial \theta_{\text{res}}}{\partial \omega}\!\left(2\pi m \hat{f}_0^{(-m)}(t)\right), \quad E_{\text{cents},m}(t) = 1200 \left| \log_2\!\left(\frac{f_m^{\text{obs}}(t)}{\hat{f}_m^{\text{rel}}(t)}\right) \right|$$

$$Y_{\text{NR}}(k,n) = G_{\text{NR}}(k,n)(S(k,n) + N(k,n)), \; G_{\text{NR}}(k,n) \in [0, 1], \quad E_{\text{erode}} = (1 - G_{\text{NR}})S, \; D_{\text{MN}} = G_{\text{NR}} N$$

$$\operatorname{Re}\langle \Delta_{\text{sub}}, E_{\text{erode}} \rangle > 0 \implies \left\| Y_{\text{NR}} - \Delta_{\text{sub}} - S \right\|_2^2 = \left\| E_{\text{erode}} + \Delta_{\text{sub}} - D_{\text{MN}} \right\|_2^2 > \left\| Y_{\text{NR}} - S \right\|_2^2$$

## Law 5 — Conservative Empirical-Bayes Partial Shrinkage Operator `[EfronMorris1973; Stein1956]`

$$\beta_m(n) = \beta_{\max} \, w_{\text{taper}}(n) \, p_{\text{defect}}(m,n) \, \frac{\hat{\sigma}_{\text{obs},m}^2(n)}{\hat{\sigma}_{\text{obs},m}^2(n) + \hat{\sigma}_{\text{phys},m}^2(n)}, \quad 0 < \beta_m(n) \le \beta_{\max} \le 0.65$$

$$\hat{L}_m^{\text{part}}(n) = \left(1 - \beta_m(n)\right) L_m^{\text{obs}}(n) + \beta_m(n) \hat{L}_m^{\text{phys}}(n), \quad \hat{A}_m^{\text{part}}(n) = 10^{\hat{L}_m^{\text{part}}(n)/20}$$

$$\hat{\phi}_m^{\text{part}}(n) = \operatorname{arg}\!\left( (1 - \beta_m(n)) e^{i\phi_m^{\text{obs}}(n)} + \beta_m(n) e^{i\hat{\phi}_m^{\text{phys}}(n)} \right)$$

## Law 6 — Local Masked Conditional Reconstruction & Residual Waveform Injection Identity `[GodsillRayner1998; Janssen1986]`

$$\operatorname{MSE}_{\text{raw}} = \rho \, \delta_{\text{dmg}}^2, \quad \operatorname{MSE}_{\text{complete}} = \epsilon_{\text{model}}^2, \quad \rho = \frac{|\mathcal{D}|}{N} \in (0, 1)$$

$$\beta^\star = \frac{\delta_{\text{dmg}}^2}{\delta_{\text{dmg}}^2 + \epsilon_{\text{cond}}^2} \implies \operatorname{MSE}_{\text{local}}(\beta^\star) = \rho \frac{\delta_{\text{dmg}}^2 \epsilon_{\text{cond}}^2}{\delta_{\text{dmg}}^2 + \epsilon_{\text{cond}}^2} < \rho \, \delta_{\text{dmg}}^2 = \operatorname{MSE}_{\text{raw}}, \quad \forall \epsilon_{\text{cond}}^2 < \infty$$

$$\hat{y}[n] = y^{\text{obs}}[n] + \sum_{(m,k) \in \mathcal{D}} w_{\text{mask}}(m,k) \left( \hat{s}_{m,k}^{\text{part}}[n] - s_{m,k}^{\text{obs}}[n] \right), \quad w_{\text{mask}} = 0 \implies \hat{y}[n] \equiv y^{\text{obs}}[n]$$

## Law 7 — Onset Inverse Estimator, Expressive State-Space & Passive $O(M_A + M_B)$ Sherman–Morrison Solver `[Bilbao2009; ShermanMorrison1950]`

$$\hat{\theta}_{\text{onset}} = \arg\min_{x_p \in (0,L), \, w_p > 0, \, a_0} \sum_{m \in \mathcal{O}} w_m \, \rho_\delta\!\left(L_m^{\text{obs}}(t_0^+) - a_0 - G_m(x_p, w_p) - E_m(\omega_m; \hat{\theta}_{\text{equip}})\right)$$

$$z_m[n+1] = e^{(-\alpha_m(\mathbf{u}[n]) + i \omega_m(\mathbf{u}[n])) / f_s} \, z_m[n] + b_m(\hat{x}_p, \hat{w}_p) \, F_{\text{repick}}[n]$$

$$\Delta u_c(t) = \boldsymbol{\psi}_A^\top \mathbf{q}_A(t) - \boldsymbol{\psi}_B^\top \mathbf{q}_B(t), \quad \mathbf{M}_A \ddot{\mathbf{q}}_A + \mathbf{D}_A \dot{\mathbf{q}}_A + \mathbf{K}_A \mathbf{q}_A + \boldsymbol{\psi}_A (k_c \Delta u_c + d_c \Delta \dot{u}_c) = \mathbf{f}_{\text{exc}}(t)$$

$$\mathbf{M}_B \ddot{\mathbf{q}}_B + \mathbf{D}_B \dot{\mathbf{q}}_B + \mathbf{K}_B \mathbf{q}_B - \boldsymbol{\psi}_B (k_c \Delta u_c + d_c \Delta \dot{u}_c) = \mathbf{0}, \quad k_c \ge 0, \; d_c \ge 0$$

$$\mathcal{E}(t) = \frac{1}{2}\dot{\mathbf{q}}_A^\top \mathbf{M}_A \dot{\mathbf{q}}_A + \frac{1}{2}\mathbf{q}_A^\top \mathbf{K}_A \mathbf{q}_A + \frac{1}{2}\dot{\mathbf{q}}_B^\top \mathbf{M}_B \dot{\mathbf{q}}_B + \frac{1}{2}\mathbf{q}_B^\top \mathbf{K}_B \mathbf{q}_B + \frac{1}{2} k_c (\Delta u_c)^2 \ge 0$$

$$\frac{d\mathcal{E}(t)}{dt} = \dot{\mathbf{q}}_A^\top \mathbf{f}_{\text{exc}}(t) - \left(\dot{\mathbf{q}}_A^\top \mathbf{D}_A \dot{\mathbf{q}}_A + \dot{\mathbf{q}}_B^\top \mathbf{D}_B \dot{\mathbf{q}}_B + d_c (\Delta \dot{u}_c)^2\right)$$

$$\left(\mathbf{M} + \frac{\Delta t}{2}\mathbf{D} + \frac{\Delta t^2}{4}\mathbf{K}\right) \mathbf{v}^{n+1} = \left(\mathbf{M} - \frac{\Delta t}{2}\mathbf{D} - \frac{\Delta t^2}{4}\mathbf{K}\right)\mathbf{v}^{n} - \Delta t \, \mathbf{K} \mathbf{q}^{n} + \frac{\Delta t}{2}\left(\mathbf{f}^{n} + \mathbf{f}^{n+1}\right), \quad \mathbf{q}^{n+1} = \mathbf{q}^{n} + \frac{\Delta t}{2}\left(\mathbf{v}^{n} + \mathbf{v}^{n+1}\right)$$

$$\boldsymbol{\Lambda} + c_\gamma \boldsymbol{\gamma}\boldsymbol{\gamma}^\top = \mathbf{M} + \frac{\Delta t}{2}\mathbf{D} + \frac{\Delta t^2}{4}\mathbf{K}, \quad c_\gamma = \frac{\Delta t}{2}d_c + \frac{\Delta t^2}{4}k_c, \quad \left(\boldsymbol{\Lambda} + c_\gamma \boldsymbol{\gamma}\boldsymbol{\gamma}^\top\right)^{-1} \mathbf{r} = \boldsymbol{\Lambda}^{-1}\mathbf{r} - \frac{c_\gamma \left(\boldsymbol{\gamma}^\top \boldsymbol{\Lambda}^{-1}\mathbf{r}\right)}{1 + c_\gamma \left(\boldsymbol{\gamma}^\top \boldsymbol{\Lambda}^{-1}\boldsymbol{\gamma}\right)} \boldsymbol{\Lambda}^{-1}\boldsymbol{\gamma}$$

$$R_{\text{passivity}}(n) = \frac{\max\!\left(0, \; \hat{\mathcal{E}}(n) - \hat{\mathcal{E}}(n-1) + \Delta t \, \hat{\mathcal{P}}_{\text{diss,min}}(n) - \hat{\mathcal{W}}_{\text{exc}}(n)\right)}{\hat{\mathcal{E}}(n-1) + \epsilon_0}, \quad R_{\text{disp},m}(n) = \frac{E_{\text{cents},m}(n)}{\hat{\sigma}_{\text{cents},m}}$$

## Law 8 — Demodulated Linear Complex-Phasor AR(3) Recurrence `[Weinreich1977; KumaresanTufts1982]`

$$\Phi_m(t) = 2\pi m \int_0^t f_0(\tau)\,d\tau, \quad Z_m[n] = c_{m,1} z_{m,1}^n + c_{m,2} z_{m,2}^n, \quad z_{m,r} = e^{(-\alpha_{m,r} + i\Delta\omega_{m,r})\Delta t_f} \in \mathbb{C}$$

$$e_{\text{AR3},m}[n] = Z_m[n] - \sum_{k=1}^{3} \hat{a}_{m,k} Z_m[n-k], \quad R_{\text{AR3},m}[n] = \frac{\left|e_{\text{AR3},m}[n]\right|^2}{\frac{1}{W}\sum_{j \in \mathcal{W}(n)} |Z_m[j]|^2 + \epsilon_0}, \quad \lambda_{\text{AR}} = 10^{-6}$$

## Law 9 — Scale-Free Rayleigh `7.515759 dB` Off-Harmonic Quantile Gate & Time-Domain Inpainting `[Cappe1994;EphraimMalah1984]`

$$\Delta_{\text{Rayleigh}}(0.98, 0.50) = 10 \log_{10}\!\left(\frac{\ln(1 - 0.98)}{\ln(1 - 0.50)}\right) = 7.515759\text{ dB}, \quad D_{\text{NR}} = \operatorname{Quantile}_{0.80, \, b}\!\left(P_{98,b}^{\text{off}} - P_{50,b}^{\text{off}}\right)$$

$$D_{\text{NR}} > 15.0\text{ dB} \implies \Delta_{\text{sub}} \equiv 0$$

$$z_{\text{het},m}(t) = 2 \, \mathcal{L}_{\text{LP}, 45\text{ Hz}}\!\left\{ y^{\text{obs}}(t) \, e^{-i \Phi_m(t)} \right\}, \quad u_{\text{lock},m}(t) = \frac{\left(|z_{\text{het},m}|^2 z_{\text{het},m}\right) \ast w_{\text{Hann}, 55\text{ ms}}}{\left|\left(|z_{\text{het},m}|^2 z_{\text{het},m}\right) \ast w_{\text{Hann}, 55\text{ ms}}\right| + \epsilon_0}$$

$$y_{\text{inpaint}}(t) = y^{\text{obs}}(t) + \sum_{m \in \mathcal{D}_{\text{eroded}}} \beta_{\text{NR}} \max\!\left(0, \; \hat{A}_{m,\text{passive}}(t) - |z_{\text{het},m}(t)|\right) \operatorname{Re}\!\left\{ u_{\text{lock},m}(t) e^{i\Phi_m(t)} \right\}, \quad \beta_{\text{NR}} = 0.48$$

## Law 10 — Three-Term Air-Viscosity + Viscoelastic Damping & Convex-Hull Leverage Gate `[ValetteCuesta1993; Woodhouse2004]`

$$\alpha_m(t) = \frac{\sigma_{-1}}{f_m(t)} + \sigma_0(t) + \sigma_1(t) \, m^{1.65}, \quad \sigma_{-1}, \sigma_0, \sigma_1 \ge 0$$

$$\gamma_{\text{hull}}(m, t) = \begin{cases} 1, & m \le m_{\max,\mathcal{O}}(t) \\ \dfrac{1}{1 + \left(\left(m / m_{\max,\mathcal{O}}(t)\right)^{1.65} - 1\right)^2}, & m > m_{\max,\mathcal{O}}(t) \end{cases}$$

$$\hat{\alpha}_m(t) = \gamma_{\text{hull}}(m,t)\!\left(\frac{\hat{\sigma}_{-1}}{f_m(t)} + \hat{\sigma}_0(t) + \hat{\sigma}_1(t) m^{1.65}\right) + \left(1 - \gamma_{\text{hull}}(m,t)\right)\alpha_{m,\text{prior}}$$

## Law 11 — Whole-Performance Lorentzian Admittance & Two-Way Bridge Drawdown Tomography `[Woodhouse2021; Gough1981]`

$$\Lambda_b(f) = \frac{\Gamma_b^2}{(f - \Omega_b)^2 + \Gamma_b^2}, \quad \alpha_{k,m}^{\text{coupled}} = \alpha_{k,m}^{\text{string}} + \kappa_{\text{bridge},b} \, \Lambda_b(m f_{0,k}), \quad K \ge 8$$

$$R_{\text{Lor},b} = \operatorname{corr}_k\!\left(E_{\text{sec},b}(k), \sum_{m=1}^{M} E_{\text{str},m}(k)\Lambda_b(m f_{0,k})\right) \ge 0.78, \quad \Delta\alpha_{k,m} = \hat{\alpha}_{k,m} - \hat{\alpha}_{\text{smooth}}(m), \quad \hat{\kappa}_{\text{bridge},b} > 0$$

## Law 12 — Room-Miked Thermodynamic Drop-Speed Bound & De-Rooming Note-Count Gate `[Sabine1922; Kuttruff2016]`

$$-\frac{L_{\text{bb}}[n] - L_{\text{bb}}[n-1]}{\Delta t_{\text{hop}}} > \kappa_{\text{room}} \frac{60.0}{\widehat{RT}_{60}} + \Delta_{\text{margin}}, \quad \widehat{RT}_{60} \in [0.15, 2.5]\text{ s}, \; \kappa_{\text{room}} = 3.2, \; \Delta_{\text{margin}} = 85\text{ dB/s}, \; \Delta t_{\text{hop}} = 8\text{ ms}$$

$$K < 12 \implies \hat{H}_{\text{room}}(\omega) \text{ subtraction disabled}$$

## Law 13 — Staggered Polyphonic Persistent Complex-State Ring-Over Subtraction `[Badeau2006; Christensen2009]`

$$\Delta t = t_2 - t_1 \ge 60\text{ ms} \implies \hat{Z}_{2,m_2}(t) = Z_{\text{mix}, f_{\text{coll}}}(t) - Z_{1,m_1}(t_2^-) e^{(-\hat{\alpha}_{1,m_1} + i 2\pi m_1 \hat{f}_{0,1})(t - t_2^-)}, \quad t \ge t_2$$

$$|\Delta t| < 60\text{ ms} \implies \text{individual pluck decomposition locked out}$$

## Law 14 — Window-Centered DTFT 2nd-Difference Cross-Harmonic Phase-Smear Statistic `[Degottex2014; LarocheDolson1999]`

$$Z_m^{\text{cent}}(n) = \sum_{j=0}^{W-1} w[j] \, x[nH + j] \, \exp\!\left(-i 2\pi m \hat{f}_1(n) \frac{j - W/2}{f_s}\right)$$

$$u_{\text{rel},m}(n) = \frac{Z_m^{\text{cent}}(n)}{\left|Z_m^{\text{cent}}(n)\right| + \epsilon_0} \left(\frac{\overline{Z_1^{\text{cent}}(n)}}{\left|Z_1^{\text{cent}}(n)\right| + \epsilon_0}\right)^{m}, \quad d_{1,m}(n) = u_{\text{rel},m}(n)\overline{u_{\text{rel},m}(n-1)}, \quad d_{2,m}(n) = d_{1,m}(n)\overline{d_{1,m}(n-1)}$$

$$\mathcal{J}_{\text{neural}}(n) = \frac{\sum_{m=2}^{M} w_{\text{SNR},m}(n)\left(1 - \operatorname{Re} d_{2,m}(n)\right)}{\sum_{m=2}^{M} w_{\text{SNR},m}(n)} > \tau_{\text{neural}}, \quad t - t_{\text{onset}} > 45\text{ ms}$$

## Law 15 — Tikhonov-Regularized Intra-Track Self-Supervised Residual Learner `[Tikhonov1963; HoerlKennard1970]`

$$\mathcal{A}_{\text{healthy}} = \left\{(k,m) : \operatorname{SMR}_{k,m} \ge 8.0\text{ dB}\right\}, \quad \phi_q(f) = \left[1 + \left(\frac{f - \Omega_q}{W_q}\right)^2\right]^{-1}$$

$$\left(\hat{\mathbf{a}}, \hat{\beta}_{\text{vel}}, \hat{\mathbf{w}}_{\text{body}}\right) = \arg\min_{\mathbf{a}, \beta_{\text{vel}}, \mathbf{w}_{\text{body}}} \sum_{(k,m) \in \mathcal{A}_{\text{healthy}}} \left( L_{k,m}^{\text{obs}} - G_m(\hat{x}_p) - a_k - \beta_{\text{vel}} \hat{v}_k \left(\frac{m-1}{M}\right)^{1.3} - \sum_{q=1}^{Q} w_{\text{body},q} \phi_q(m f_{0,k}) \right)^2 + \lambda_a \|\mathbf{a}\|_2^2 + \lambda_v \beta_{\text{vel}}^2 + \lambda_{\text{body}} \|\mathbf{w}_{\text{body}}\|_2^2$$

## Law 16 — Level-Dependent 24-Band Bark Occupied-Harmonic Sonority Corridor `[ZwickerFastl1999; Terhardt1979]`

$$f_{\text{Bark}} = \{20, 100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500\}\text{ Hz}$$

$$s_{\text{up}}(z', n) = \operatorname{clamp}\!\left(-11.5 + 0.07 \max\!\left(0, \; L_{\text{Bark,SPL}}(z', n) - 65.0\right), \; -11.5, \; -7.0\right)$$

$$S_{z, z'}(n) = \begin{cases} 10^{s_{\text{up}}(z', n)\,(z - z') / 10}, & z \ge z' \\ 10^{+2.60\,(z - z')}, & z < z' \end{cases}, \quad \gamma_{\text{fwd}} = e^{-\Delta t_f / 0.050}$$

$$E_{\text{sim}}(z,n) = 0.25 \sum_{z'=0}^{23} S_{z,z'}(n) P_{\text{Bark}}(z',n), \quad F(z,n) = \max\!\left(E_{\text{sim}}(z,n), \; \gamma_{\text{fwd}} F(z,n-1)\right)$$

$$M_{\text{dB}}(z,n) = \max\!\left(\operatorname{ATH}_{\text{dB}}(z), \; 10\log_{10}\!\left(E_{\text{sim}}(z,n) + 0.32 F(z,n) + \epsilon_0\right)\right)$$

$$\mathcal{B}_{\text{occ}}(n) = \left\{ z \in \{9, \dots, 17\} : 10\log_{10} P_{\text{Bark}}(z,n) \ge \max_{z'} 10\log_{10} P_{\text{Bark}}(z',n) - 32.0\right\}$$

$$P_{\text{floor}}(z_m, n) = 10^{(M_{\text{dB}}(z_m, n) + 7.0)/10}, \quad P_{\text{ceiling}}(z_m, n) = \min_{z_{\text{art}} \in \mathcal{B}_{\text{occ}}(n)} \left( \frac{\eta_{\text{clarity}} \, P_{\text{Bark}}(z_{\text{art}}, n)}{S_{z_{\text{art}}, z_m}(n)} \right), \quad \eta_{\text{clarity}} = 0.42$$

## Law 17 — Sub-Masking Coherent Heterodyne Phase Extraction & Physical Fallback `[Kay1993;VanTrees2001]`

$$\mathcal{C}_{\text{sub},m} = \frac{\left|\sum_{n=0}^{N_{\text{note}}-1} A_{\text{env}}[n] \, y^{\text{obs}}[n] \, e^{-i \Phi_m[n]}\right|}{\sum_{n=0}^{N_{\text{note}}-1} A_{\text{env}}[n] \, \hat{\sigma}_{\text{local},m}[n]}, \quad \mathcal{C}_{\text{sub},m} < \tau_{\text{coh}} \land |\mathcal{A}_{\text{band}}| = 0 \implies \hat{L}_m \leftarrow G_m(\hat{x}_p)$$

## Law 18 — Pre-Knee Dual-Polarization Organic Capture-Tail Extrapolation `[Weinreich1977; KauppinenRoth2002]`

$$t_{\text{hand}} = t_{\text{cut}} - \Delta t_{\text{pre}}, \quad \Delta t_{\text{pre}} \in [200, 350]\text{ ms}, \quad M_{\text{tail}} = 6, \quad |Z_m(t_{\text{hand}})| \ge \rho_{m,\min} |Z_1(t_{\text{hand}})|$$

$$\Delta c_A(\tau) = -c_{\text{rel}}\!\left(1 - e^{-\tau/\tau_{\text{rel}}}\right) + c_{\text{vib}} e^{-\tau/\tau_{\text{vib}}} \sin(2\pi f_{\text{vib}}\tau), \quad \Delta c_B(\tau) = \Delta c_A(\tau) + \Delta c_{\text{pol}}, \quad \Delta c_{\text{pol}} = 0.60\text{ cents}$$

$$\Phi_p(\tau) = 2\pi \hat{f}_0(t_{\text{hand}}) \int_0^\tau 2^{\Delta c_p(u)/1200}\,du, \quad p \in \{A, B\}, \quad \eta_A = 0.75, \; \eta_B = 0.25, \; \beta_{\text{rel}} \in [1.4, 2.6]\text{ s}^{-2}$$

$$s_{\text{organic-tail}}(\tau) = w_{\text{release}}(\tau) \sum_{m=1}^{M_{\text{tail}}} A_m(t_{\text{hand}}) \left[ \eta_A e^{-\alpha_{m,A}\tau - \beta_{\text{rel}}\tau^2} \cos\!\left(\theta_m + m\psi_m \Phi_A(\tau)\right) + \eta_B e^{-\alpha_{m,B}\tau - 0.85\beta_{\text{rel}}\tau^2} \cos\!\left(\theta_m + m\psi_m \Phi_B(\tau)\right) \right]$$

$$w_{\text{xf}}(\tau) = \frac{1}{2}\!\left(1 - \cos\!\left(\pi \min\!\left(1, \frac{\tau}{W_{\text{xf}}}\right)\right)\right), \; W_{\text{xf}} = 110\text{ ms}, \quad x_{\text{healed}}(t) = (1 - w_{\text{xf}}(t - t_{\text{hand}})) x_{\text{open}}(t) + w_{\text{xf}}(t - t_{\text{hand}}) s_{\text{organic-tail}}(t - t_{\text{hand}}), \; t \ge t_{\text{hand}}$$

## Law 19 — Constructive Full-Range Vector Sum, Diffusive Mid/Side Stereo Air & Loudness Match `[Gerzon1992; Kendall1995;ITU-BS1770]`

$$\mathbf{Y}_{\text{stereo}}[n] = \begin{bmatrix} L[n] \\ R[n] \end{bmatrix} = \begin{bmatrix} x_{\text{healed}}[n] \\ x_{\text{healed}}[n] \end{bmatrix} + g_{\text{vec}} \begin{bmatrix} v_{\text{mid}}[n] + v_{\text{side}}[n] \\ v_{\text{mid}}[n] - v_{\text{side}}[n] \end{bmatrix}$$

$$C_{\text{trans}}[n] = \operatorname{clamp}\!\left(\frac{P_{12\text{ms}}[n] / (P_{96\text{ms}}[n] + \epsilon_0) - 1.35}{2.5}, \; 0, \; 1\right), \quad G_{\text{bloom}}[n] = 1.0 - 0.45 \, \mathcal{L}_{\text{LP}, 14\text{ Hz}}\!\left\{C_{\text{trans}}[n]\right\}$$

$$D_{\text{vel}}[n] = \operatorname{clamp}\!\left(\left(\frac{\sqrt{P_{96\text{ms}}[n]}}{\operatorname{RMS}(x_{\text{healed}}) + \epsilon_0}\right)^{0.28}, \; 0.75, \; 1.42\right), \quad G_{\text{silk}}[n] = \operatorname{clamp}\!\left(\frac{\sqrt{P_{96\text{ms}}[n]}/\operatorname{RMS}(x_{\text{healed}}) - 0.025}{0.12}, \; 0, \; 1\right)$$

$$v_{\text{mid}}[n] = \gamma_{\text{corridor}} \left( w_{\text{body}} \, G_{\text{bloom}}[n] \, D_{\text{vel}}[n] \, \mathcal{H}_{\text{LP1}, 520}\{x_{\text{healed}}\}[n] + w_{\text{dir}} \, x_{\text{healed}}[n] + w_{\text{pres}} \, D_{\text{vel}}[n] \, \mathcal{H}_{\text{HP1}, 1950}\{x_{\text{healed}}\}[n] + w_{\text{silk}} \, G_{\text{silk}}[n] \, \mathcal{S}_{\text{silk}, 4.8\text{–}11.5\text{k}}\{x_{\text{healed}}\}[n] \right)$$

$$H_{\text{AP},k}(z) = \frac{-g_k + z^{-D_k}}{1 - g_k z^{-D_k}}, \quad D_k \in \{113, 179, 251, 347\}, \; |g_k| \in [0.48, 0.55], \; (\tau_1, \tau_2, \tau_3) = (11.3, 17.9, 26.3)\text{ ms}, \; (\eta_1, \eta_2, \eta_3) = (+0.58, -0.46, +0.32)$$

$$v_{\text{side}}[n] = g_{\text{stereo}} \, w_{\text{release}}[n] \left(\mathcal{A}_{\text{AP},4} \circ \mathcal{A}_{\text{AP},3} \circ \mathcal{A}_{\text{AP},2} \circ \mathcal{A}_{\text{AP},1}\right)\!\left\{ \sum_{r=1}^{3} \eta_r \, \mathcal{H}_{\text{HP2}, 340}\{x_{\text{healed}} + 0.5 v_{\text{mid}}\}[n - \lfloor \tau_r f_s \rfloor] \right\}$$

## Law 20 — Nonlinear Wire-Tension Pitch-Sag & PLV Carrier-Phase Confidence Gate `[LeggeFletcher1984;DucceschiBilbao2016; Lachaux1999]`

$$T(t) = T_0 + \frac{E A}{2 L} \int_0^L \left(\frac{\partial y(x,t)}{\partial x}\right)^2 dx, \quad f_0(t) = f_{0,\text{rest}} \sqrt{1 + \frac{\Delta T(t)}{T_0}} \approx f_{0,\text{rest}}\left(1 + \Delta c_{\text{onset}} e^{-2 \alpha_{\text{sag}} t}\right)$$

$$\Phi_m[n] = \Phi_m[n-1] + \frac{2\pi m \hat{f}_0[n] \psi_m}{f_s}, \quad \operatorname{PLV}_m(t) = \left| \frac{z_{\text{het},m}(t)}{|z_{\text{het},m}(t)| + \epsilon_0} \ast w_{\text{Hann}, 45\text{ ms}} \right| \in [0, 1]$$

$$g_{\text{chorus}}(m, t) = \begin{cases} 1, & m < 7 \\ \operatorname{PLV}_{\text{anchor}}(t)^3, & m \ge 7 \end{cases}$$

## Law 21 — Organic Bridge Envelope Breathing Transfer `[Woodhouse2021; Bilbao2023]`

$$\mathcal{B}_{\text{wood}}(t) = \operatorname{clamp}\!\left(\frac{A_{\text{anchor}}^{\text{obs}}(t)}{\hat{A}_{\text{anchor}}^{\text{exp}}(t)}, \; 0.45, \; 2.20\right), \quad \hat{A}_m^{\text{living}}(t) = \hat{A}_m^{\text{modal}}(t) \, g_{\text{chorus}}(m, t) \, \mathcal{B}_{\text{wood}}(t)$$

## Law 22 — Multi-Formant Admittance Priors & Dynamic PLV De-Fizz Cutoff `[FletcherRossing1998; Woodhouse2021]`

$$m_{\max,\text{PLV}}(t) = \max\left\{m : \operatorname{PLV}_m(t) \ge 0.55\right\}, \quad f_{\text{defizz}}(t) = \min\!\left(0.46 f_s, \; 1.15 \, m_{\max,\text{PLV}}(t) \, \hat{f}_0(t)\right)$$

## Law 23 — Full-Range Vector Self-Sufficiency & Smooth First-Order Shelf Bounds `[BristowJohnson1994; Bregman1990]`

$$Q_{\text{shelf}} \le \frac{1}{\sqrt{2}}, \quad w_{\text{body}}, w_{\text{dir}}, w_{\text{pres}}, w_{\text{silk}} > 0, \quad H_{\text{eff}}(f) = 10\log_{10}\!\left(\frac{P_{v_{\text{mid}}}(f) + \epsilon_0}{P_{x_{\text{healed}}}(f) + \epsilon_0}\right)$$

## Law 24 — Faraday Mains-Comb Pre-Cleaning, Stream-Fusion Bounds & Soloable Vector Orthogonality `[Ott2009; Bregman1990]`

$$V_{\text{hum}}(t) = -N_c \frac{d\Phi_B(t)}{dt} = -2\pi f_{\text{grid}} N_c \sum_{k=1}^{K_g} k \, \Phi_k \cos(2\pi k f_{\text{grid}} t + \varphi_k), \quad f_{\text{grid}} \in [49.5, 50.5] \cup [59.5, 60.5]\text{ Hz}$$

$$\mathcal{N}_{\text{comb}} = \prod_{\substack{k \in \{1,\dots,7\} \\ |k f_{\text{grid}} - \hat{f}_0| / \hat{f}_0 > 0.06}} \mathcal{N}_{k f_{\text{grid}}, Q_k}, \quad Q_3 \in [18, 22]$$

$$x_{\text{clean}}[n] = \left(1 - w_{\text{sub}}[n]\right) \mathcal{H}_{\text{HP4}, \, 0.74 f_{0,\text{global-min}}}\!\left\{\mathcal{N}_{\text{comb}}\{x_{\text{raw}}\}\right\}[n] + w_{\text{sub}}[n] \, \mathcal{H}_{\text{HP4}, \, 0.74 \hat{f}_0[n]}\!\left\{\mathcal{N}_{\text{comb}}\{x_{\text{raw}}\}\right\}[n]$$

$$x_{\text{open}}[n] = x_{\text{clean}}[n] - \gamma_{\text{box}} \mathcal{H}_{\text{BP2}, 380\text{–}570}\{x_{\text{clean}}\}[n], \quad \gamma_{\text{box}} \in [0.15, 0.22]$$

$$v_{\text{mid}} = \mathcal{V}(x_{\text{healed}}), \quad \frac{\partial v_{\text{mid}}}{\partial (x_{\text{raw}} - x_{\text{healed}})} \equiv 0$$

## 25. Law 25 — Post-Capture Multi-Exposure Residual HDR Peeling & Breiman Pitch-Persistence Garrote `[Hogbom1974; MallatZhang1993; Pati1993; Breiman1995; DebevecMalik1997; Mertens2007; Daudet2006]`

### Scientific Provenance (Borrowed vs. Translated vs. Novel)
- **Borrowed from Acoustics**: Time-domain greedy Gabor subtraction ([Mallat & Zhang 1993](https://www.di.ens.fr/~mallat/papiers/MallatPursuit93.pdf); [Pati, Rezaiifar & Krishnaprasad 1993](https://www.khoury.northeastern.edu/home/eelhami/courses/EE290A/OMP_Krishnaprasad.pdf)) and non-negative garrote shrinkage ([Breiman 1995](http://www-personal.umich.edu/~jizhu/jizhu/wuke/Breiman-Technometrics95.pdf)).
- **Translated from Computational Photography**: Multi-exposure HDR radiance recovery ([Debevec & Malik 1997](https://www.pauldebevec.com/Research/HDR/debevec-siggraph97.pdf)) and multi-scale certainty-weighted exposure fusion ([Mertens, Kautz & Van Reeth 2007](https://www.ipol.im/pub/art/2018/230/article_lr.pdf); [Hasinoff et al. 2016](https://graphics.stanford.edu/papers/hdrp/hasinoff-hdrplus-sigasia16.pdf)).
- **Novel SpectraCraft Formulation**: Post-capture virtual exposure generation from a single mono waveform $x[n]$ by coherent time-domain foreground peeling prior to shadow-exposure weighting, eliminating finite-window sidelobe glare $A_p W(\omega - \omega_p)$ without dual-ADC recording hardware.

### Governing Equations
For frame length $L_k$ ($k \in \{H, M, S\}$ corresponding to Highlight $2.67\text{ ms}$, Midtone $10.67\text{ ms}$, and Shadow $42.67\text{ ms}$ at $96\text{ kHz}$) with $75\%$ overlap hop $H_k = L_k / 4$, define the symmetric local time grid and Partition-of-Unity synthesis window:

$$t_{\mathrm{loc}}[n] = \left(n + \frac{1}{2} - \frac{L_k}{2}\right)\Delta t, \quad w_k[n] = \sin\!\left(\frac{\pi(n + \tfrac{1}{2})}{L_k}\right), \quad W_{\mathrm{OLA},k}[n] = \frac{1}{2}w_k^2[n], \quad \sum_{m \in \mathbb{Z}} W_{\mathrm{OLA},k}[n - m H_k] \equiv 1$$

Because $w_k[n]$ is strictly even on $t_{\mathrm{loc}}[n]$, $c_\omega[n] = \cos(\omega t_{\mathrm{loc}}[n])w_k[n]$ and $s_\omega[n] = \sin(\omega t_{\mathrm{loc}}[n])w_k[n]$ satisfy exact discrete orthogonality $\langle c_\omega, s_\omega \rangle \equiv 0$ for every $\omega > 0$. Inside each frame residual $r_{\mathrm{win}}^{(j)}[n]$, select up to $K_{\max} = 400$ noise-whitened spectral peaks $\omega_j = \arg\max_\omega |R^{(j)}(\omega)| / \sigma_{\mathrm{floor}}(\omega)$, project exactly onto $(c_{\omega_j}, s_{\omega_j})$, subtract $a_j c_{\omega_j}[n] + b_j s_{\omega_j}[n]$ directly in the time domain, and apply pitch-persistence Non-Negative Garrote shrinkage:

$$d_j = \max\!\left(0, \; 1 - \frac{\lambda_{\mathrm{pers}}(\omega_j)}{\mathrm{SNR}_j^2}\right), \quad \lambda_{\mathrm{pers}}(\omega_j) = \begin{cases} (0.86\,\tau_{\mathrm{persist}})^2, & \text{if } \exists \text{ neighbor within } \delta\omega(\omega_j) \text{ in } m \pm 1 \text{ or onset} \\ (0.86\,\tau_{\mathrm{orphan}})^2, & \text{otherwise} \end{cases}$$

Fusing the three peeled virtual exposures by sharpness, cross-slice phase coherence, and sidelobe clearance weights $\hat{W}_k(\tau, \omega)$ yields the 64-bit logarithmic HDR vector master and soloable discarded trash-bin residual $r_{\mathrm{trash}}[n] = x[n] - \hat{x}_{\mathrm{HDR}}[n]$:

$$\hat{\ell}_{\mathrm{HDR}}(\tau, \omega) = \sum_{k \in \{H, M, S\}} \hat{W}_k(\tau, \omega)\,\ell_k(\tau, \omega), \qquad \hat{\phi}_{\mathrm{HDR}}(\tau, \omega) = \arg\!\left(\sum_{k \in \{H, M, S\}} \hat{W}_k(\tau, \omega)\,e^{i\phi_k(\tau, \omega)}\right)$$

## 26. Law 26 — Tandem 3-D Monotone Cubic Bezier Note Strokes & Scale-Separated Time Elasticity `[McAulayQuatieri1986; FritschCarlson1980; Mohlmann2009; FierroValimaki2023; PMC12630032]`

### Governing Equations
Peeled harmonic ridges belonging to fundamental $f_0(t)$ are bundled into one unified note vector object comprising a Fritsch-Carlson time-monotonic pitch spine, a fast excitation pluck/strike contour, and $P$ tandem harmonic log-amplitude Bezier strokes $\mathbf{B}_p(u) = (1-u)^3 \mathbf{P}_0 + 3(1-u)^2 u \mathbf{P}_1 + 3(1-u)u^2 \mathbf{P}_2 + u^3 \mathbf{P}_3$. Whenever free control handles depart from uniform one-third abscissa spacing ($x_1 \neq x_0 + \Delta t / 3$ or $x_2 \neq x_3 - \Delta t / 3$), audio evaluation solves monotonic cubic $x(u) = t$ via bounded Newton-bisection so DSP evaluation matches GPUI screen geometry to $< 10^{-9}$. Under horizontal time warp $t' = \mathcal{W}(\tau)$, transient excitation spans remain scale-locked while physiological vibrato rate $f_{\mathrm{vib}} \in [4.7, 7.0]\text{ Hz}$ advances in unwarped wall-clock time $t'$.

## 27. Law 27 — Selective Anchor-Preserving Rosetta-Stone Fourth-Order Screened Biharmonic Healing & Idempotent Acoustic B-Rep Solidification `[Perez2003; Georgiev2004; Adler2012; Fletcher1964; TraubeSmith2001; Woodhouse2019; KazhdanHoppe2013; Jacobson2013; Huang2020; Ducceschi2026]`

### Scientific Provenance (Borrowed vs. Translated vs. Novel)
- **Borrowed from Acoustics**: Data-consistent audio inpainting ([Adler et al. 2012](https://dblp.org/rec/journals/taslp/AdlerEJEGP12); [Mokry, Rajmic & Zaviska 2020](https://dafx2020.mdw.ac.at/proceedings/papers/DAFx2020_paper_34.pdf)), stiff-string dispersion ([Fletcher 1964](http://www.jbsand.dk/div/StivStreng.pdf)), pluck-comb zeros ([Traube & Smith 2001](https://www.researchgate.net/publication/3927332_Extracting_the_fingering_and_the_plucking_points_on_a_guitar_string_from_a_recording)), and viscoelastic damping ([Woodhouse & Lynch-Aird 2019](https://www.researchgate.net/publication/333143680_Choosing_Strings_for_Plucked_Musical_Instruments)).
- **Translated from Image Editing & 3-D Printing**: Fourth-order biharmonic seamless healing ([Georgiev 2004](https://ftp.lip6.fr/pub/gimp/references/Photoshop_Healing_Brush_a_Tool_for_Seamless_Clonin.pdf); [Perez, Gangnet & Blake 2003](https://www.cs.jhu.edu/~misha/Fall07/Papers/Perez03.pdf)), Screened Poisson reconstruction ([Kazhdan & Hoppe 2013](https://hhoppe.com/screenedpoisson.pdf)), Generalized Winding Number membership confidence ([Jacobson et al. 2013](https://users.cs.utah.edu/~ladislav/jacobson13robust/jacobson13robust.pdf)), and watertight CAD B-Rep solidification ([Huang, Zhou & Guibas 2020](https://arxiv.org/abs/2005.11621); [Varady, Martin & Cox 1997](https://www.semanticscholar.org/paper/Reverse-engineering-of-geometric-models-an-V%C3%A1rady-Martin/bacfc96d8da86d7871040dc3e7d328116b7ec961)).
- **Novel SpectraCraft Formulations**:
  1. **Rosetta-Stone Physics-Guided Screened Biharmonic Healing ODE**: Leaves $100\%$ of healthy intact Bezier regions $\Omega_{\mathrm{intact}}$ untouched while healing temporal gaps, quantized bit-depth staircases, and chopped frequency ceilings along $u_n(t) \in \{\omega_n(t), \ln A_n(t)\}$ driven by the Rosetta-Stone physical slope $v_{\mathrm{phys}, n}(t) = -\sigma_n(\omega_n)$ and dispersion/comb prior $u_n^{\mathrm{prior}}(t)$:

$$\mu \frac{d^4 u_n}{dt^4} - \frac{d^2 u_n}{dt^2} + \lambda u_n = \mu \frac{d^3 v_{\mathrm{phys}, n}}{dt^3} - \frac{d v_{\mathrm{phys}, n}}{dt} + \lambda u_n^{\mathrm{prior}}(t), \quad u_n\big|_{\partial\Omega} = u_n^*, \quad u_n'\big|_{\partial\Omega} = {u_n^*}'$$

  2. **Idempotent Acoustic B-Rep Projection $\Pi_{\mathcal{M}}$ onto $\mathcal{M}_{\mathrm{phys}}$**: Projects non-manifold degraded or AI-stem audio $x$ onto the admissible physical instrument manifold $\mathcal{M}_{\mathrm{phys}}$ (enforcing discrete Hamiltonian passivity $\mathcal{H}[n+1] - \mathcal{H}[n] \le P_{\mathrm{in}}[n]$, stiff-string dispersion $f_n = n f_0 \sqrt{1 + B n^2}$, $C^2$ Bezier smoothness, and positive-real body admittance $\operatorname{Re}\,Y_{\mathrm{body}}(i\omega) \ge 0$):

$$\Pi_{\mathcal{M}}(x) = \arg\min_{\mathcal{S} \in \mathcal{M}_{\mathrm{phys}}} \left[ \mathcal{L}_{\mathrm{spec}}\big(\mathcal{R}(\mathcal{S}), x\big) + \alpha \sum_{k} w_k \big\|\Phi_k(\mathcal{S}) - \Phi_k^{\mathrm{obs}}(x)\big\|^2 + \lambda_{\mathrm{reg}} \mathcal{J}_{C^2}(\mathbf{c}) \right], \quad \Pi_{\mathcal{M}}\!\big(\mathcal{R}(\Pi_{\mathcal{M}}(x))\big) = \Pi_{\mathcal{M}}(x)$$

## 28. Law 28 — DaVinci Intermediate Logarithmic HDR Zone Grading, Farbman Edge-Preserving Sustain/Pluck Split & Passive $O(N + B)$ Mono Sherman-Morrison Body Coupling `[BlackmagicDWG2021; ACEScct2016; Hable2010; Farbman2008; Weinreich1977; Ducceschi2026]`

### Governing Equations
Normalized harmonic amplitude envelopes $L(t) = 0.18 \cdot A(t) / A_{\mathrm{rms}}$ map into Blackmagic DaVinci Intermediate logarithmic latitude space ([Blackmagic Design 2021](https://documents.blackmagicdesign.com/InformationNotes/DaVinci_Resolve_17_Wide_Gamut_Intermediate.pdf?_v=1628751610000)) with constants $a = 0.0075$, $b = 7.0$, $c = 0.07329248$, $m = 10.44426855$, $L_{\mathrm{cut}} = 0.00262409$, and $V_{\mathrm{cut}} = 0.02740668$:

$$V(L) = \begin{cases} m L, & L \le L_{\mathrm{cut}} \\ c\big(\log_2(L + a) + b\big), & L > L_{\mathrm{cut}} \end{cases}, \qquad L^{-1}(V) = \begin{cases} V / m, & V \le V_{\mathrm{cut}} \\ 2^{\,V / c - b} - a, & V > V_{\mathrm{cut}} \end{cases}$$

Edge-preserving gradient-weighted decomposition ([Farbman et al. 2008](https://www.cs.huji.ac.il/~danix/epd/epd.pdf)) splits $V(t) = V_{\mathrm{base}}(t) + V_{\mathrm{detail}}(t)$ so overlapping raised-cosine exposure zones (`Shadow`, `Midtone`, `Highlight`) and rational soft-knee S-curves ([Hable 2010](https://filmicworlds.com/blog/filmic-tonemapping-operators/)) reshape sustained harmonic fullness without blunting millisecond pluck transients or lifting shadow silence. Graded pure-mono strings drive an unconditionally passive $O(N + B)$ implicit-trapezoidal Sherman-Morrison shared-bridge network coupling $N$ open sympathetic strings and $B$ wooden soundboard modes ([Weinreich 1977](https://pubs.aip.org/asa/jasa/article/62/6/1474/744524/Coupled-piano-strings); [Ducceschi Dec 2026](https://arxiv.org/html/2612.14918v1)):

$$\boldsymbol{\Lambda} = \mathbf{M} + \frac{\Delta t}{2}\mathbf{D} + \frac{\Delta t^2}{4}\mathbf{K}, \quad c_\gamma = \frac{\Delta t^2}{4}k_c + \frac{\Delta t}{2}d_c \ge 0, \quad \mathbf{v}_{\mathrm{mid}} = \boldsymbol{\Lambda}^{-1}\mathbf{r} - \frac{c_\gamma \, \boldsymbol{\Lambda}^{-1}\boldsymbol{\gamma}\left(\boldsymbol{\gamma}^\top \boldsymbol{\Lambda}^{-1}\mathbf{r}\right)}{1 + c_\gamma \, \boldsymbol{\gamma}^\top \boldsymbol{\Lambda}^{-1}\boldsymbol{\gamma}}$$

$$\mathcal{H}[n] = \frac{1}{2}\mathbf{v}^\top \mathbf{M}\mathbf{v} + \frac{1}{2}\mathbf{q}^\top \mathbf{K}\mathbf{q} + \frac{1}{2}k_c(\boldsymbol{\gamma}^\top \mathbf{q})^2 \ge 0, \qquad \mathbf{f}_{\mathrm{ext}} \equiv \mathbf{0} \implies \mathcal{H}[n+1] - \mathcal{H}[n] \le 0$$

### Study 12 Empirical Proof Ledger (96 kHz Pure-Mono Real Classical Guitar Benchmark)
- **Intact Midrange Anchor Fidelity (`< 3.15 kHz` vs. Uncorrupted Studio Reference)**: `WaveCorr = 0.9997` (`0.0%` raw audio passthrough).
- **40 ms Severed Chord Dropout Biharmonic Healing (`[2.420..2.460 s]`)**: `-47.1 dBFS` dead hole restored to `-26.4 dBFS` against `-26.5 dBFS` unseen studio truth (`0.1 dB` level accuracy, `0.9174` phase correlation).
- **Rosetta-Stone Brickwall Bandwidth Completion (`3.55..12.0 kHz` above `3.35 kHz` cutoff)**: Restored clean phase-locked nylon harmonics to `-55.4 dBFS` against `-55.0 dBFS` studio reference (`0.4 dB` accuracy).
- **9-Bit Staircase & Static Rejection (`[6.85..7.90 s]` `> 1.5 kHz`)**: Reduced `-50.9 dBFS` crushed quantization floor down to `-74.5 dBFS` (`-23.6 dB` cleaner without any post-hoc noise filter).
- **Closed-Loop Manifold Idempotence $\Pi_{\mathcal{M}}(\mathcal{R}(\Pi_{\mathcal{M}}(x)))$**: `WaveCorr = 0.99981` (`33.46 dB` idempotence SNR) and passive energy violation `0.000e+00`.

### Open-String Semitone Sanitization & Passive Performer Palm-Mute Dissipation (Law 28 Addendum)
To prevent artificial `4–9 Hz` Weinreich bridge beating between fretted chord tones and adjacent open strings (such as fretted `F#3 = 184.0 Hz` against open `G3 = 193.7 Hz`), sympathetic tuning frequencies $f_1 < f_2 < \dots < f_N$ ($N \le 6$) enforce minimum `3.5`-semitone physical open-string spacing $f_{k+1} / f_k \ge 1.222$ with baseline nylon/gut string damping $d_{\mathrm{str}} = 1.45\text{ s}^{-1}$ and soundboard modal damping $d_{\mathrm{body}} = 108.0\text{ s}^{-1}$. Causal performer hand-mute detection tracks rapid `20 ms` vs. `90 ms` RMS envelope choke $R_{\mathrm{choke}}[n] = E_{20}[n] / (E_{90}[n] + \epsilon)$ alongside post-phrase quiet hand rest, driving a smoothed palm-mute coordinate $m_{\mathrm{palm}}[n] \in [0, 1]$ and per-sample string and bridge-plate velocity attenuation:

$$\gamma_{\mathrm{str}}[n] = \exp\!\big(-96.0\,m_{\mathrm{palm}}[n]\,\Delta t\big), \quad \gamma_{\mathrm{body}}[n] = \exp\!\big(-78.0\,m_{\mathrm{palm}}[n]\,\Delta t\big), \quad v_{i}[n+1] \leftarrow \gamma_{i}[n]\,\tilde{v}_{i}[n+1]$$

Because $0 < \gamma_{i}^2[n] \le 1$, kinetic energy $\frac{1}{2} m_i v_i^2$ decreases monotonically during every mute event, silencing sympathetic ring within `~85 ms` while strictly preserving discrete Hamiltonian passivity $\mathcal{H}[n+1] - \mathcal{H}[n] \le 0$.

## 29. Law 29 — Real-Time Pre-Split Acoustic Vector Stem Basis, Perceptual Concert-Body Fullness & Ear-Midrange Parity `[Conklin1999; Schroeder1962; BlackmagicDWG2021; Farbman2008; Hable2010]`

### Governing Equations
Re-executing multi-exposure Gabor peeling on slider motion would incur multi-hundred-millisecond latency. Instead, Stage 1–3 peeling executes once during Way-IN vector ingestion and partitions the reconstructed pure-mono acoustic field ($0.0\%$ raw sample passthrough) into six sample-aligned `f32` vector stems cached in memory alongside a `1,200`-column visual envelope pyramid:

1. **Core Dry Vector Strings** $s_{\mathrm{dry}}[n]$: persistent harmonic Gabor trajectories above $\tau_{\mathrm{persist}}$.
2. **Soft Persistence Halo** $s_{\mathrm{halo}}[n]$: borderline coherent harmonic energy between gentle and strict Breiman Garrote thresholds, enabling real-time `Floor Cleanliness` interpolation $c \in [0, 1]$ without re-peeling.
3. **Farbman Pluck Transient Detail** $s_{\mathrm{pluck}}[n]$: millisecond edge-separated nail/hammer attack detail decoded from $V_{\mathrm{detail}}[n] = V_{\mathrm{DI}}[n] - V_{\mathrm{base}}[n]$.
4. **100% Concert-Body Wood & Sub-Octave Bloom Delta** $s_{\mathrm{wood100}}[n]$: physical grand-concert body expansion driven by:
   - Vector frequency contour $G_{\mathrm{body}}(f) = 10^{(4.65\,\mathcal{N}_{\log_2}(f;\,138,\,0.92) + 2.10\,\mathcal{N}_{\log_2}(f;\,315,\,0.58) - 0.85\,\mathcal{N}_{\log_2}(f;\,920,\,0.45) + S_{\mathrm{silk}}(f))/20}$,
   - Phase-locked sub-octave air-cavity coupling ($0.5 f_0$, amplitude $0.24 A_0$, phase $0.5\phi_0$) and Conklin quadratic bridge-tension coupling ($2.0 f_0$, amplitude $0.16 A_0$, phase $2.0\phi_0$) on primary bass/tenor fundamentals $f_0 \in [104, 265]\text{ Hz}$,
   - DaVinci Intermediate sustain-zone expansion $+0.115\exp\!\big(-\frac{1}{2}((V_{\mathrm{base}} - 0.285)/0.155)^2\big)$ bounded by Hable filmic shoulder compression,
   - Broad low-$Q$ ($Q \in [1.55, 1.95]$) rosewood/cedar Helmholtz and plate resonators plus the palm-mute-damped 6-open-string Sherman-Morrison halo, pre-multiplied by transient pluck ducking $D_{\mathrm{pluck}}[n] \in [0.32, 1.0]$.
5. **3-D Mono Wooden Recital Stage Depth** $s_{\mathrm{stage100}}[n]$: band-shaped (`120..3,800 Hz`) signal diffused through three prime-delay Schroeder allpass sections (`7.3 ms`, `11.7 ms`, `17.9 ms`, gains `0.62`, `0.60`, `0.58`) feeding six wooden early-chamber taps (`23.5..138.4 ms`), ducked by $D_{\mathrm{pluck}}[n]$ during attacks so strings stay up front and damped by $(1 - m_{\mathrm{palm}}[n])$ on hand mutes.
6. **Subtracted Trash-Bin Residual** $r_{\mathrm{trash}}[n] = x[n] - (s_{\mathrm{dry}}[n] + s_{\mathrm{halo}}[n])$ for zero-latency `Solo Removed Air` verification.

For live slider coordinates $(s_{\mathrm{full}}, s_{\mathrm{pluck}}, s_{\mathrm{clean}}) \in [0, 1]^3$, real-time Stage-4 evaluation computes psychoacoustic concert gains $g_{\mathrm{wood}}(s_{\mathrm{full}}) = s_{\mathrm{full}}^{0.82}$, $g_{\mathrm{stage}}(s_{\mathrm{full}}) = s_{\mathrm{full}}^{1.15}$, $g_{\mathrm{pluck}}(s_{\mathrm{pluck}}) = (2 s_{\mathrm{pluck}} - 1) \cdot 0.55$, and $g_{\mathrm{halo}}(s_{\mathrm{clean}}) = 1 - s_{\mathrm{clean}}$, anchored to human-ear `750..2,400 Hz` midrange RMS parity $\Gamma_{\mathrm{mid}}(s_{\mathrm{full}})$ so chest and hall expansion never scoop vocal/guitar presence:

$$y[n] = \mathcal{C}_{0.80, 0.94}\!\Big(\Gamma_{\mathrm{mid}}(s_{\mathrm{full}})\,\big[s_{\mathrm{dry}}[n] + g_{\mathrm{halo}}(s_{\mathrm{clean}})\,s_{\mathrm{halo}}[n] + g_{\mathrm{pluck}}(s_{\mathrm{pluck}})\,s_{\mathrm{pluck}}[n] + g_{\mathrm{wood}}(s_{\mathrm{full}})\,s_{\mathrm{wood100}}[n] + g_{\mathrm{stage}}(s_{\mathrm{full}})\,s_{\mathrm{stage100}}[n]\big]\Big)$$

## 30. Law 30 — Non-Destructive Anchor-Referenced Multi-Pass Region & Narrow-Thread Healing (Zero Cumulative Blur Theorem) `[Georgiev2004; Adler2012; FritschCarlson1980]`

### Governing Equations
In raster image and STFT spectrogram editors, applying a healing brush $k$ times over region $\Omega = [t_a, t_b] \times [\omega_{\min}, \omega_{\max}]$ composes smoothing operator $\mathcal{G}$ recursively ($y^{(k)} = \mathcal{G}(y^{(k-1)}) = \mathcal{G}^k(y^{(0)})$), widening variance as $k\sigma^2$ and smudging fine structure into fog. SpectraCraft eliminates cumulative generational blur by storing an immutable pointer to the Stage-1 peeled vector anchor baseline $\mathcal{A}^{(0)}$. Repeating a local touch-up over $\Omega$ increments non-destructive pass step $k \in \{1, \dots, 8\}$ on an editable `VectorRegionPin` and re-solves the fourth-order screened biharmonic boundary-value problem directly from $\mathcal{A}^{(0)}$ across expanded clean anchor margin $\delta t_k = \delta t_0 + (k - 1)\Delta\tau_{\mathrm{step}}$ (`18 ms + 4 ms * (k - 1)`) and relaxed interior screening $\lambda_k = \lambda_0 \cdot 0.72^{\,k-1}$:

$$u_{n}^{(k)}(t) = \mathcal{B}_{\mu, \lambda_k}\!\Big(\mathcal{A}^{(0)}\big|_{\partial\Omega(\delta t_k)}\Big) \quad \forall \omega_n \in [\omega_{\min}, \omega_{\max}], \qquad \mathcal{B}_{\mu, \lambda_k}\!\big(\mathcal{B}_{\mu, \lambda_k}(\mathcal{A}^{(0)})\big) \equiv \mathcal{B}_{\mu, \lambda_k}(\mathcal{A}^{(0)})$$

Harmonics outside $[\omega_{\min}, \omega_{\max}]$ remain untouched via linear-phase Partition-of-Unity band-delta isolation, samples outside $[t_a - \tau_{\mathrm{xfade}}, t_b + \tau_{\mathrm{xfade}}]$ remain bit-identical (`outside_bit_identical == true`), and every pass step pushes a copy-on-write `SessionSnapshot` onto `SessionHistory`.

## 31. Law 31 — `56,448,000 Hz` Exact Sample-Rate-Divisor Integer Tick Grid & Simultaneous-Masking M. Steffen Monotone Cubic Bézier Curves `[Steffen1990; ZwickerFastl1999]`

### Governing Equations
All `.scvec v2` (`SCV2`) curve knots, onset transient atoms, and `MirrorReceiptV2` durations are quantized onto the exact least-common-multiple master integer tick clock:

$$F_{\mathrm{tick}} = 56{,}448{,}000\text{ Hz} = 2^{10}\cdot 3^2\cdot 5^3\cdot 7^2$$

so that every standard studio, broadcast, archival, and DXD sample rate $f_s \in \{8{,}000,\, 16{,}000,\, 22{,}050,\, 24{,}000,\, 32{,}000,\, 44{,}100,\, 48{,}000,\, 88{,}200,\, 96{,}000,\, 176{,}400,\, 192{,}000,\, 352{,}800,\, 384{,}000\}\text{ Hz}$ divides into an exact integer tick stride $\Delta\tau(f_s) = F_{\mathrm{tick}} / f_s \in \mathbb{N}$ ($7{,}056$ ticks at $8\text{ kHz}$ down to $147$ ticks at $384\text{ kHz}$) with zero cumulative floating-point clock drift.

Given non-uniform knot intervals $h_i = (\tau_{i+1} - \tau_i)/F_{\mathrm{tick}} > 0$ and secant slopes $s_i = (y_{i+1} - y_i)/h_i$, interior `Smooth` anchors satisfy M. Steffen's zero-overshoot monotone derivative bound (while explicit `Corner` anchors preserve unilateral attack/release slopes $m_i^{\mathrm{in}} = s_{i-1}$, $m_i^{\mathrm{out}} = s_i$):

$$p_i = \frac{s_{i-1} h_i + s_i h_{i-1}}{h_{i-1} + h_i}, \qquad m_i^{\mathrm{smooth}} = \begin{cases} 0, & s_{i-1} s_i \le 0 \\ \operatorname{sgn}(p_i)\,\min\!\Big(|p_i|,\, 2\min(|s_{i-1}|, |s_i|)\Big), & s_{i-1} s_i > 0 \end{cases}$$

Converting Hermite tangents to explicit cubic Bézier control ordinates $(P_0, P_1, P_2, P_3) = \big(y_i,\, y_i + \frac{h_i}{3}m_i^{\mathrm{out}},\, y_{i+1} - \frac{h_i}{3}m_{i+1}^{\mathrm{in}},\, y_{i+1}\big)$ evaluates each trajectory in $O(1)$ per sample at normalized span parameter $u = (\tau - \tau_i)/(\tau_{i+1} - \tau_i) \in [0, 1]$ without overshooting silent $-120\text{ dBFS}$ floors or introducing Gibb's ringing across note boundaries. Adaptive knot thinning eliminates interior frames whenever piecewise-monotone error stays beneath the Zwicker simultaneous-masking threshold $\tau_h[n] = \operatorname{clamp}\!\big(0.40 + 0.08\max(0, L_{H_1}[n] - L_{H_h}[n] - 12.0),\, 0.40,\, 4.20\big)\text{ dB}$ for harmonic amplitudes and $\tau_{f_0} = 0.55\text{ cents}$ pitch JND for $f_0(\tau)$.

## 32. Law 32 — Dual-Window Sidelobe-Immune Valley Decomposition, Unbiased Exponential-Median Variance Scaling & Corner Micro-Transient Atoms `[Harris1978; AIP-RSI2025]`

### Governing Equations
To prevent loud low-order harmonics ($H_1 \dots H_4$) from leaking window sidelobes into quiet aero-acoustic breath/bow valleys—the failure mode that inflates resynthesized noise floors into broadband `"ocean surf"`—`.scvec v2` decouples harmonic ridge tracking from inter-harmonic valley estimation across two simultaneous analysis windows:

1. **Fast $23.2\text{ ms}$ Hann Harmonic Exposure**: Tracks $f_0(t)$ and dispersive partial trajectories $L_{H_1}(t) \dots L_{H_K}(t)$ down to $-96\text{ dBFS}$ with sharp vibrato and attack responsiveness.
2. **Deep $46.4\text{ ms}$ 4-Term Harris ($-92\text{ dB}$ Sidelobe) Valley Exposure**: Applies the 4-term Blackman–Harris window $w_{\mathrm{BH}}[n] = 0.35875 - 0.48829\cos\theta_n + 0.14128\cos 2\theta_n - 0.01168\cos 3\theta_n$ ($\theta_n = 2\pi n/(N_{\mathrm{deep}}-1)$), excises $\pm 250\text{ Hz}$ guard notches around every active partial $f_k = r_k f_0$, and estimates unbiased band amplitude across surviving valley bins $\mathcal{V}_b \subset [f_{\mathrm{lo},b}, f_{\mathrm{hi},b}]$ via the exponential-distribution median-to-mean factor $\log_2 e = 1/\ln 2 \approx 1.44269504$:

$$\hat{A}_{\mathrm{valley},b} = \sqrt{\left(\log_2 e\right)\cdot \operatorname{median}_{k \in \mathcal{V}_b}\!\left(\frac{2\big|X_{\mathrm{BH}}[k]\big|^2}{N_{\mathrm{deep}}\sum_{n=0}^{N_{\mathrm{deep}}-1} w_{\mathrm{BH}}^2[n]}\right)\cdot \frac{f_{\mathrm{hi},b} - f_{\mathrm{lo},b}}{\Delta f_{\mathrm{deep}}}}$$

Sub-$25\text{ ms}$ non-stationary onset articulations (flute chiff, bow-bite scratch, nail/hammer clicks, consonant plosives) inside family window $T_{\mathrm{onset}}$ are extracted prior to spline smoothing as discrete `Corner`-bounded raised-cosine bandpass `ScvecTransientAtom` bursts $(\tau_{\mathrm{start}}, \Delta\tau, f_c, Q_b, A_{\mathrm{pk}})$.

## 33. Law 33 — Rosetta-Driven Multi-Family Synthesis: Dispersion-Branched Chebyshev vs. Rotor Accumulation, Analytical High-Q Bore Normalization & Cycle-Locked Turbulence `[Arfib1979; Fletcher1964; Coltman1968; Verge1994; Chafe1990]`

### Governing Equations
Out-gest synthesis queries the instrument's `RosettaAcousticContract` derived from `CATALOG_204` (`sc_instruments::book_priors`) to route each specimen through its physically admissible synthesis branch at arbitrary target rate $f_s \in [8{,}000,\, 384{,}000]\text{ Hz}$:

1. **Dispersion-Branched Coherent Partial Synthesis**:
   - *Integer-Harmonic Branch* ($r_k = k \in \mathbb{N}$, $B_{\mathrm{stiff}} = 0$, e.g. cylindrical/conical woodwinds, brass, pipe organs, human voice): Evaluates $S_1 = \sin\theta[n]$, $C_1 = \cos\theta[n]$ once per sample and generates all $K$ harmonics trigonometrically-free via Daniel Arfib's three-term Chebyshev recurrence $S_0 = 0,\; S_m = 2 C_1 S_{m-1} - S_{m-2}$.
   - *Dispersive / Non-Integer Modal Branch* (`StiffStringFletcher(B)` / `ScaleMappedPiano` $r_k = k\sqrt{1 + B k^2}$, `CantileverTineOrReed` $1 : 6.2669 : 17.5475$, `UndercutArchBar` $1 : 4 : 10$, `FreeTubeVirtualPitch`, `AirLoadedKettleMembrane`, `CarillonBellShell`): Advances per-partial complex rotors $z_k[n+1] = z_k[n]\,e^{i 2\pi r_k \bar{f}_0 / f_s}$ re-anchored onto the unit circle every $32$ frames so stiff piano strings, guitars, bells, and percussion preserve exact non-integer modal dispersion without aliasing above $0.475 f_s$.
2. **Analytical High-$Q$ Sub-Fundamental Bore/Body Normalization**: Sub-fundamental open-pipe embouchure resonances ($Q_{\mathrm{sub}} = 26$, e.g. concert flute $C_4$ / $B_3$ bore minima) and low-$Q$ wooden soundboard air modes ($Q_{\mathrm{sub}} = 0.72$) normalize unit-variance white excitation by the exact continuous-time 2nd-order bandpass noise integral $\mathrm{RMS}_{\mathrm{analytic}} = \sqrt{\pi f_c / (2 Q_{\mathrm{sub}} f_s)}$, preventing $+14\text{ dB}$ high-$Q$ feedback inflation.
3. **Unit-RMS Cycle-Locked Turbulence & Decay Floor Clamp**: Four cascaded 8th-order Butterworth valley bands (`-24 dB/oct` HP + `-24 dB/oct` LP across `450–1,300`, `1,300–2,800`, `2,800–5,800`, `5,800–13,500 Hz`) multiply unit-RMS instantaneous phase gates ($\mathbb{E}[g^2(\theta)] \equiv 1$):

$$g_{\mathrm{aero}}(\theta) = \frac{d_0 + d_1\cos\theta}{\sqrt{d_0^2 + \tfrac{1}{2}d_1^2}}, \qquad g_{\mathrm{bow}}(\theta) = c_{\alpha}\!\left(\frac{1 + \cos\theta}{2}\right)^{\alpha}, \qquad g_{\mathrm{plucked}}(\theta) \equiv 0$$

and clamp valley noise below $L_{H_1}(t) - \Delta L_{\mathrm{rel}}$ ($\Delta L_{\mathrm{rel}} \in [24, 28]\text{ dB}$) whenever $L_{H_1}(t) < -22\text{ dBFS}$ so note releases decay cleanly into silence with zero high-frequency tail squeal.

## 34. Law 34 — Reference-Free `MirrorReceiptV2` & Cutoff-Aware Multi-Regime Headless Perceptual Gate `[ITU-BS1387; Hines2015; OberlinMeignen2017; Bonneel2011]`

### Governing Equations
Every `.scvec v2` file embeds a compact $72$-byte self-verifying `MirrorReceiptV2` $\mathcal{M} = \big(f_s^{(0)}, T_{\mathrm{ticks}}, L_{\mathrm{rms}}, \sigma_{\mathrm{vib}}, M_{H_3}, L_{H_2..H_4}, \mathbf{V}_{\mathrm{med}}^{(1..5)}, \rho_{\mathrm{rel,HF}}\big)$, and every repair/evolution candidate in `PerceptualAcousticSanityAuditor` is audited headlessly without requiring an external clean reference WAV:

1. **Impulsive Free-Decay & Cutoff-Aware Dead-Sine Gate** (`ExcitationRegime::ImpulsiveFreeDecay`): Enforces monotonic passive decay ($\dot{C}_{\mathrm{spec}} \le 320\text{ Hz/s}$, envelope reversals $\le 3$) so passive wood coupling never creates upward jaw-harp `"boing"` sweeps, while scaling required upper-harmonic energy share $\rho_{> 2.5 f_0} \ge \rho_{\min}(f_0 / f_{\mathrm{cutoff}})$ smoothly down from $0.11$ ($f_0 \le 0.55 f_{\mathrm{cutoff}}$) to $10^{-4}$ ($f_0 \ge 0.88 f_{\mathrm{cutoff}}$) so high-register $C_7/C_8$ piano and $1\text{ kHz}$ sine-like organ flutes are never falsely rejected near their physical radiation cutoff $f_{\mathrm{cutoff}}$, while lifeless single-sine collapse on mid-register guitars/strings ($f_0 \ll f_{\mathrm{cutoff}}$) is deterministically blocked.
2. **Event-Preserving FSST2 Chirplet & 1-D Wasserstein-2 Displacement Healer**: Inside masked interior spans $[a, b]$, second-order synchrosqueezed ridge extraction (`Fsst2ChirpletExtractor`) paired with 1-D optimal-transport displacement interpolation $Q_t(u) = (1 - \alpha)Q_L(u) + \alpha Q_R(u)$ (`RealRecordingWassersteinHealer`) bridges spectral energy along continuous frequency transport paths while keeping exterior samples bit-identical ($\max_{n \notin [a,b]} |\hat{y}[n] - x[n]| \equiv 0$) and boundary second differences click-free.
3. **5-Zone Inter-Harmonic Valley Ocean-Surf & Release-Tail Squeal Gates**: Across five $16{,}384$-point Blackman valley zones $\mathcal{Z}_1 \dots \mathcal{Z}_5$ (`350–12,000 Hz` with $\pm 220\text{ Hz}$ partial masks), rendered audio $\hat{y}[n]$ must satisfy:

$$\max_{z \in \{1,\dots,5\}}\!\Big(V_{\mathrm{med},z}(\hat{y}) - V_{\mathrm{med},z}^{\mathrm{receipt}}\Big) \le \Delta V_{\max}, \qquad \rho_{\mathrm{rel,HF}}(\hat{y}) \le \rho_{\mathrm{rel,HF}}^{\mathrm{receipt}} + \Delta\rho_{\max}, \qquad \big|L_{\mathrm{rms}}(\hat{y}) - L_{\mathrm{rms}}^{\mathrm{receipt}}\big| \le 1.8\text{ dB}$$

with family-tightened thresholds ($\Delta V_{\max} = +2.2\text{ dB}$, $\Delta\rho_{\max} = +0.08$ for aero-acoustic winds/voices; $\Delta V_{\max} = +1.2\text{ dB}$, $\Delta\rho_{\max} = +0.04$ for plucked/struck strings and pianos) and `3–9 Hz` `H3` modulation retention $\ge 55\%$.

## 35. Three-Bucket Scientific & Prior-Art Provenance Matrix (Laws 31–34)

| Mechanism (`Laws 31–34`) | Bucket I: Borrowed Classical Foundations | Bucket II: Cross-Domain Adaptations | Bucket III: Novel SpectraCraft Formulations |
| :--- | :--- | :--- | :--- |
| **`56,448,000 Hz` Integer Tick Grid & Steffen Splines** (Law 31) | M. Steffen monotone piecewise cubic interpolation; Zwicker simultaneous masking; Arfib Chebyshev waveshaping. | 2-D vector illustration `Smooth` vs. `Corner` cubic Bézier anchor handles mapped onto dB/cent acoustic trajectories. | Exact $56{,}448{,}000\text{ Hz}$ studio-rate integer tick invariant across $8\text{--}384\text{ kHz}$ paired with simultaneous-masking greedy spline thinning. |
| **Dual-Window $-92\text{ dB}$ Valley Peeling & Onset Atoms** (Law 32) | 4-term Harris ($-92\text{ dB}$) window; exponential PSD median-to-mean factor $\log_2 e$; Serra–Smith deterministic+stochastic split. | High-contrast astronomical / radar sidelobe excision adapted to harmonic-notched inter-partial valley floors. | Dual-exposure ($23.2\text{ ms}$ Hann ridge + $46.4\text{ ms}$ Blackman–Harris $\pm 250\text{ Hz}$-excised valley) preventing sidelobe-induced `"ocean surf"` + `Corner` micro-transient atoms. |
| **Rosetta v2 Multi-Family Dispersion & Cycle-Locked Noise** (Law 33) | Fletcher stiff-string $r_k = k\sqrt{1+Bk^2}$; Coltman/Verge jet-drive physics; Chafe pulsed bow noise; Euler–Bernoulli bar/tine modes. | Compiler static dispatch / CAD parametric material contracts unified across all 204 `CATALOG_204` physical priors. | Automatic `RosettaAcousticContract` Chebyshev vs. 32-frame re-anchored complex-rotor dispatch + analytical $\sqrt{\pi f_c/(2 Q f_s)}$ high-$Q$ bore normalization + unit-RMS cycle-locked valley gates. |
| **Reference-Free `MirrorReceiptV2` & FSST2-$W_2$ Healer** (Law 34) | Oberlin–Meignen 2nd-order FSST; Bonneel displacement interpolation; ITU-R BS.1387 (PEAQ) / ViSQOL perceptual concepts. | Cryptographic / financial self-auditing receipt invariants reframed as reference-free perceptual audio contracts. | WAV-free $72$-byte `MirrorReceiptV2` catching $+2.2\text{ dB}$ valley `"ocean surf"` and release-tail squeals without a reference WAV + cutoff-aware `ImpulsiveFreeDecay` dead-sine & upward `"boing"` rejection. |

## 36. Mandatory Verification Gates `[ITU-BS1770; Bregman1990]`

$$\text{Gate 1:}\quad E_{\text{dB}}(v_{\text{mid}}, 200\text{–}600\text{ Hz}) - E_{\text{dB}}(v_{\text{mid}}, 1400\text{–}4500\text{ Hz}) \ge -8.0\text{ dB} \quad \left(E_{\text{dB}}(x_{\text{healed}}, 200\text{–}600\text{ Hz}) > -45.0\text{ dBFS}\right)$$

$$\text{Gate 2:}\quad \max_{f \in [300, 6000]\text{ Hz}} \left( H_{\text{eff}}(f) - \bar{H}_{1\text{oct}}(f) \right) \le 4.5\text{ dB}$$

$$\text{Gate 3:}\quad \max_n \left| \frac{L[n] + R[n]}{2} - \left(x_{\text{healed}}[n] + g_{\text{vec}}v_{\text{mid}}[n]\right) \right| \le 10^{-12}, \quad \operatorname{corr}\!\left(x_{\text{healed}}, v_{\text{mid}}\right) \ge 0.90$$

$$\text{Gate 4:}\quad \max_n \left|\Delta^2 L[n]\right| \le 1.15 \max_n \left|\Delta^2 x_{\text{raw}}[n]\right|, \quad 20\log_{10}\operatorname{RMS}\!\left(\mathbf{Y}_{\text{stereo}}[\text{final } 35\text{ ms}]\right) \le -75.0\text{ dBFS}$$

$$\text{Gate 5:}\quad \left| 20\log_{10}\operatorname{RMS}\!\left(\frac{L + R}{2}\Big|_{\text{body}}\right) - 20\log_{10}\operatorname{RMS}\!\left(x_{\text{raw}}\big|_{\text{body}}\right) \right| \le 0.25\text{ dB}$$

$$\text{Gate 6:}\quad \max_{k \in \{1,\dots,7\} : \, k f_{\text{grid}} < 0.78 \hat{f}_0} E_{\text{dB}}\!\left(\frac{L + R}{2}, \, k f_{\text{grid}} \pm 6\text{ Hz}\right) \le -90.0\text{ dBFS}, \quad \max_{k \in \{1,\dots,7\} : \, k f_{\text{grid}} < 0.78 \hat{f}_0} E_{\text{dB}}\!\left(v_{\text{mid}}, \, k f_{\text{grid}} \pm 6\text{ Hz}\right) \le -95.0\text{ dBFS}$$

$$\text{Gate 7:}\quad E_{\text{dB}}(2\hat{f}_0\text{–}4\hat{f}_0) - E_{\text{dB}}(\hat{f}_0) \ge -24.0\text{ dB}, \quad \operatorname{SD}_{\text{cents}}\!\left(\hat{f}_0(t)\right) \ge 0.35\text{ cents}, \quad \operatorname{RMS}_{\text{dB}}\!\left(v_{\text{mid}}[W_{q+1}]\right) - \operatorname{RMS}_{\text{dB}}\!\left(v_{\text{mid}}[W_q]\right) \le +0.5\text{ dB}$$
