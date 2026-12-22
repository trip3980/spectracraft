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

## 25. Mandatory 7-Gate `spectracraft-qa audit-vector-layer` Inequalities `[ITU-BS1770; Bregman1990]`

$$\text{Gate 1:}\quad E_{\text{dB}}(v_{\text{mid}}, 200\text{–}600\text{ Hz}) - E_{\text{dB}}(v_{\text{mid}}, 1400\text{–}4500\text{ Hz}) \ge -8.0\text{ dB} \quad \left(E_{\text{dB}}(x_{\text{healed}}, 200\text{–}600\text{ Hz}) > -45.0\text{ dBFS}\right)$$

$$\text{Gate 2:}\quad \max_{f \in [300, 6000]\text{ Hz}} \left( H_{\text{eff}}(f) - \bar{H}_{1\text{oct}}(f) \right) \le 4.5\text{ dB}$$

$$\text{Gate 3:}\quad \max_n \left| \frac{L[n] + R[n]}{2} - \left(x_{\text{healed}}[n] + g_{\text{vec}}v_{\text{mid}}[n]\right) \right| \le 10^{-12}, \quad \operatorname{corr}\!\left(x_{\text{healed}}, v_{\text{mid}}\right) \ge 0.90$$

$$\text{Gate 4:}\quad \max_n \left|\Delta^2 L[n]\right| \le 1.15 \max_n \left|\Delta^2 x_{\text{raw}}[n]\right|, \quad 20\log_{10}\operatorname{RMS}\!\left(\mathbf{Y}_{\text{stereo}}[\text{final } 35\text{ ms}]\right) \le -75.0\text{ dBFS}$$

$$\text{Gate 5:}\quad \left| 20\log_{10}\operatorname{RMS}\!\left(\frac{L + R}{2}\Big|_{\text{body}}\right) - 20\log_{10}\operatorname{RMS}\!\left(x_{\text{raw}}\big|_{\text{body}}\right) \right| \le 0.25\text{ dB}$$

$$\text{Gate 6:}\quad \max_{k \in \{1,\dots,7\} : \, k f_{\text{grid}} < 0.78 \hat{f}_0} E_{\text{dB}}\!\left(\frac{L + R}{2}, \, k f_{\text{grid}} \pm 6\text{ Hz}\right) \le -90.0\text{ dBFS}, \quad \max_{k \in \{1,\dots,7\} : \, k f_{\text{grid}} < 0.78 \hat{f}_0} E_{\text{dB}}\!\left(v_{\text{mid}}, \, k f_{\text{grid}} \pm 6\text{ Hz}\right) \le -95.0\text{ dBFS}$$

$$\text{Gate 7:}\quad E_{\text{dB}}(2\hat{f}_0\text{–}4\hat{f}_0) - E_{\text{dB}}(\hat{f}_0) \ge -24.0\text{ dB}, \quad \operatorname{SD}_{\text{cents}}\!\left(\hat{f}_0(t)\right) \ge 0.35\text{ cents}, \quad \operatorname{RMS}_{\text{dB}}\!\left(v_{\text{mid}}[W_{q+1}]\right) - \operatorname{RMS}_{\text{dB}}\!\left(v_{\text{mid}}[W_q]\right) \le +0.5\text{ dB}$$
