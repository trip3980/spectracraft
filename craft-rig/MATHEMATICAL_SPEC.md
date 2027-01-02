# CraftRig — Mathematical Foundations of Convergent Frontier-Model Engineering

## 1. Constrained Tier Batch-Size Optimization ($J_\tau(b)$)

Let tier $\tau \in \{\mathrm{Easy}, \mathrm{Medium}, \mathrm{Hard}\}$ have per-card independent first-attempt verification probability $s_\tau \in (0, 1]$, per-pass compile/link setup cost $c_{\mathrm{fixed}} > 0$, per-card edit/reasoning cost $c_{\mathrm{edit},\tau} > 0$, and pairwise diff-coupling penalty $\gamma_\tau \ge 0$. For a batch of $b \ge 1$ cards compiled together under container memory envelope $M_{\mathrm{base}}(g) + b\,\Delta M_\tau(g) \le 0.80\,M_{\max}$, the expected cost per cleared card is:

$$J_\tau(b) = \frac{c_{\mathrm{fixed}} + b\,c_{\mathrm{edit},\tau} + \gamma_\tau \frac{b(b-1)}{2} + \bigl(1 - s_\tau^b\bigr)c_{\mathrm{fixed}}\bigl(1 + \mathbb{I}_{b>1}\log_2 b\bigr)}{b\,s_\tau^b}$$

At benchmarked repository parameters ($M_{\max} = 4096\text{ MiB}$, $c_{\mathrm{fixed}} = 45\text{ s}$):
- **Easy** ($s = 0.96, c_{\mathrm{edit}} = 6\text{ s}, \gamma = 0.05$): $b^*_{\mathrm{Easy}} = 7$ (`24.83 s/card` vs `55.00 s/card` at $b=1$, a `2.21x` speedup).
- **Medium** ($s = 0.84, c_{\mathrm{edit}} = 18\text{ s}, \gamma = 4.5$): $b^*_{\mathrm{Med}} = 2$ (`79.36 s/card`).
- **Hard** ($s = 0.45, c_{\mathrm{edit}} = 60\text{ s}, \gamma = 35.0$): $b^*_{\mathrm{Hard}} \equiv 1$ (`288.3 s/card`), whereas $b = 10$ yields $s^{10} = 3.405 \times 10^{-4}$ and $J_{\mathrm{Hard}}(10) = 709,067.8\text{ s/card}$ (`2,459.2x` cost explosion).

## 2. Root-Pinned Reachability Closure & Staged-Interrupt Dead-Code Partition

Let $G = (V_{\mathrm{prod}} \sqcup V_{\mathrm{test}}, E_{\mathrm{prod}} \sqcup E_{\mathrm{test}})$ be the brace-balanced, comment- and string-stripped symbol reference graph. Define the Protected Root Set $\mathcal{E}_0$ including active unfinished interrupt symbols $\mathcal{E}_{\mathrm{staged}}$:

$$\mathcal{E}_0 = \mathcal{E}_{\mathrm{bin}} \;\cup\; \mathcal{E}_{\mathrm{ffi}} \;\cup\; \mathcal{E}_{\mathrm{sdk}} \;\cup\; \mathcal{E}_{\mathrm{ui}} \;\cup\; \mathcal{E}_{\mathrm{staged}}, \qquad \mathcal{R}^*(G, \mathcal{E}_0) = \bigcup_{k=0}^{|V_{\mathrm{prod}}|} \operatorname{Post}_{\mathrm{prod}}^k(\mathcal{E}_0)$$

Every unreachable production item $v \in V_{\mathrm{prod}} \setminus \mathcal{R}^*(G, \mathcal{E}_0)$ partitions into:
1. **$D_3$ (`DeadShimMask`)**: items carrying `#[allow(dead_code)]`.
2. **$D_2$ (`TestOnlyZombie`)**: $v \in \operatorname{Post}_{\mathrm{test}}(V_{\mathrm{test}}) \setminus \mathcal{R}^*(G, \mathcal{E}_0)$ (superseded modules kept alive solely by obsolete unit tests).
3. **$D_1$ (`PhantomPublicOrphan`)**: $v \in V_{\mathrm{prod}} \setminus (\mathcal{R}^*(G, \mathcal{E}_0) \cup D_2 \cup D_3)$ (unreachable `pub` items inside internal library crates invisible to `rustc`'s per-crate `dead_code` lint).

## 3. Anti-"Charlotte's Web" Hub-and-Spoke Graph Invariants

Partition workspace modules into $M = M_{\mathrm{core}} \sqcup M_{\mathrm{spokes}} \sqcup M_{\mathrm{shell}}$. The sideways spoke-tangling density $\tau_{\mathrm{web}}$ and ratcheted line ceiling $B(m)$ satisfy:

$$\tau_{\mathrm{web}}(G_{\mathrm{mod}}) = \bigl|\{(u, v) \in E_{\mathrm{mod}} : u, v \in M_{\mathrm{spokes}},\; u \neq v\}\bigr| = 0, \qquad \forall m \in M:\; L(m) \le B(m)$$

where $B(m) = L_{\mathrm{hard}} = 1800$ for all non-grandfathered modules and $B(m) = L_{\mathrm{ratchet}}(m)$ is strictly non-increasing on grandfathered legacy monoliths queued in `split_backlog`.

## 4. Orthogonal OOM Down-Shifting & Hypothesis Contraction on Hard Cards

For a singleton Hard card ($b^* = 1$) with compilable sub-step bookmarks $\Sigma = \{0, A, B, C, D\}$, compile gears $G_0 \succ G_1 \succ G_2 \succ G_3$ ($3400 \to 1650 \to 890 \to 171\text{ MiB}$), and finite candidate hypothesis set $\mathcal{H}_0$ ($|\mathcal{H}_0| = N$), atomic pre-compile sentinel `compile_in_flight.lock` separates environment kills from logical falsifications:

$$\bigl(\sigma_{t+1},\; G_{t+1},\; \mathcal{H}_{t+1}\bigr) = \begin{cases}
(\sigma_t,\; G_{\min(k+1,\,3)},\; \mathcal{H}_t) & \text{if }\texttt{compile\_in\_flight.lock}\text{ survived (OOM kill: }0\text{ logical strikes)} \\[4pt]
(\sigma_t,\; G_k,\; \mathcal{H}_t) & \text{if lock absent }\land\text{ bytes }\neq \operatorname{snap}(\sigma_t)\text{ (mid-edit timeout rollback)} \\[4pt]
(\sigma_t,\; G_k,\; \mathcal{H}_t \setminus \{h_t\}) & \text{if normal exit }\land\text{ gate falsified }h_t\text{ (SHA-256 exclusion)} \\[4pt]
(\sigma_t + 1,\; G_k,\; \mathcal{H}_t) & \text{if sub-step compiled and passed gate}
\end{cases}$$

Under SHA-256 diff exclusion, $|\mathcal{H}_m| = N - m$, bounding logical attempts by $T_{\mathrm{solve}} \le N$ instead of $\mathbb{E}[T_{\mathrm{amnesiac}}] = \infty$.

## 5. Decidable Boolean Algebra of Pluggable User Discipline Cartridges

CraftRig factors total system validity into $\mathcal{S} = \langle \mathcal{L}_{\mathrm{core}},\, \mathcal{D}_{\mathrm{user}} \rangle$, where $\mathcal{L}_{\mathrm{core}}$ is the domain-independent epistemic convergence engine (Sections 1–4) and $\mathcal{D}_{\mathrm{user}} = \bigl(\mathcal{P}_{\mathrm{glob}},\, \mathcal{P}_{\mathrm{tok}},\, \mathcal{P}_{\mathrm{dir}},\, \mathcal{G}_{\mathrm{human}}\bigr)$ is a pluggable creator discipline cartridge evaluated over workspace state $W$:

$$\mathcal{D}_{\mathrm{user}}(W) \iff \Bigl(\forall g \in \mathcal{P}_{\mathrm{glob}}:\; \mathcal{F}_W \cap \operatorname{Suffix}(g) = \emptyset\Bigr) \;\land\; \Bigl(\forall p \in \mathcal{P}_{\mathrm{tok}}:\; \operatorname{Hits}_{\mathrm{san}}(W, p) = 0\Bigr) \;\land\; \Bigl(\forall (A \not\to B) \in \mathcal{P}_{\mathrm{dir}}:\; E_{\mathrm{san}}(A, B) = \emptyset\Bigr) \;\land\; \Bigl(\forall h \in \mathcal{G}_{\mathrm{human}}:\; \neg\operatorname{AutoPassed}(W, h)\Bigr)$$

Archaeological onboarding $\mathcal{I}_{\mathrm{arch}}(W_0)$ estimates empirical adherence ratios $\hat{\rho}(r) = |\{f \in W_0 : f \models r\}| / |W_0|$ across existing or reference repositories (activating strict bans when $\hat{\rho} \ge \theta_r$, e.g., $\theta_{\mathrm{unsafe}} = 0.75$, $\theta_{\mathrm{panic}} = 0.85$) while delegating non-inferable philosophical choices ($Q_1$ Red Lines, $Q_2$ Plug-In Seam, $Q_3$ Human Sensory Gate) to human calibration. Mid-project user corrections $c_t$ compile monotonically via $\mathcal{D}_{t+1} = \mathcal{D}_t \cup \{\kappa(c_t)\}$, converting conversational guidance into permanent decidable checks.

## 6. Epoch Lyapunov Termination & Anti-Flattery Cryptographic Green Witness

Across complete `(Patrol -> Fix)` epochs $e = 1, 2, \dots$ under `No-Crime, No-Edit` (`breaking_input.len() >= 12`), satisfied user cartridge $\mathcal{D}_{\mathrm{user}}(W) = \mathrm{true}$, and locked oracle digest $H_{\mathrm{oracle}}(\mathrm{live}) \equiv H_{\mathrm{oracle}}(\mathrm{locked})$, read-only Patrol holds latent defects $F_{\mathrm{lat}}$ constant while driving unread rooms $U \to 0$, and each Fix pass either eliminates $\ge 1$ latent defect or escalates a two-strike card monotonically into $E_{\mathrm{esc}}$:

$$\mathcal{V}\bigl(S^{(e)}\bigr) = F_{\mathrm{lat}}\bigl(S^{(e)}\bigr) - \bigl|E_{\mathrm{esc}}\bigl(S^{(e)}\bigr)\bigr| \in \mathbb{N}, \qquad \mathcal{V}\bigl(S^{(e+1)}\bigr) < \mathcal{V}\bigl(S^{(e)}\bigr)$$

Convergence is certified strictly when the deterministic binary mints $\mathcal{C}_{\mathrm{green}} = \operatorname{SHA256}\bigl(H_{\mathrm{tree}} \,\|\, H_{\mathrm{oracle}} \,\|\, \mathcal{D}_{\mathrm{user}}(W)=\mathrm{true} \,\|\, \mathbf{r}_{\mathrm{cli}} = \mathbf{0}\bigr)$.

## 7. Sealed Challenge-Contract Monotonicity, Escape-Hatch Ratchet & 4-Stratum Rock-Pile Partition (`v1.6.0`)

Let $W_0$ denote the SHA-256-sealed workspace baseline (`craft-rig/CHALLENGE_COMPARATOR_LOCK.json`) and $W_t$ denote the live workspace after a Station-4 (`Carbon`) production edit. On comment- and string-literal-stripped production tokens, define for each module $m \in \mathcal{M}(W)$ the public signature set $\mathcal{S}_{\mathrm{pub}}(m, W)$, the inline `#[cfg(test)]` assertion count and digest $\bigl(a(m, W), H_{\mathrm{assert}}(m, W)\bigr)$, and the four-component escape-hatch ("axiom") vector $\mathbf{e}(m, W) = \bigl(e_{\mathrm{unsafe}}, e_{\mathrm{todo}}, e_{\mathrm{unwrap}}, e_{\mathrm{dead}}\bigr) \in \mathbb{N}^4$. Unattended edits are admissible if and only if:

$$
\forall m \in \mathcal{M}(W_0):\; \mathcal{S}_{\mathrm{pub}}(m, W_0) \subseteq \mathcal{S}_{\mathrm{pub}}(m, W_t) \;\land\; a(m, W_t) \ge a(m, W_0) \;\land\; \mathbf{e}(m, W_t) \le \mathbf{e}(m, W_0), \qquad \forall m_{\mathrm{new}} \in \mathcal{M}(W_t) \setminus \mathcal{M}(W_0):\; \mathbf{e}(m_{\mathrm{new}}, W_t) = \mathbf{0}
$$

with $H_{\mathrm{assert}}(m, W_t) \equiv H_{\mathrm{assert}}(m, W_0)$ whenever $a(m, W_t) = a(m, W_0) > 0$. Simultaneously, inbound production module fan-in $d_{\mathrm{in}}^{\mathrm{prod}}(m) = \bigl|\{u \in V_{\mathrm{prod}} \setminus \{m\} : (u, m) \in E_{\mathrm{prod}}\}\bigr|$ partitions $\mathcal{M}(W_t)$ deterministically into four topological rock-pile strata:

$$
V_{\mathrm{Top}} = \{d_{\mathrm{in}}^{\mathrm{prod}} = 0 \lor \text{test}\}\;(b^* \le 7), \quad V_{\mathrm{L2}} = \{1 \le d_{\mathrm{in}}^{\mathrm{prod}} \le 2\}\;(b^* \le 2), \quad V_{\mathrm{L1}} = \{3 \le d_{\mathrm{in}}^{\mathrm{prod}} \le 6\}\;(b^* = 1), \quad V_{\mathrm{L0}} = \{d_{\mathrm{in}}^{\mathrm{prod}} \ge 7\}\;(b^* = 1)
$$

## 8. Sandbox Footprint Admission Envelope & Chat-R&D Compute-Preservation Routing

Let a candidate dependency or R&D proposal $P$ carry peak single-job linker resident set $M_{\mathrm{link}}(P)$, required non-Rust container sysroot header count $H_{\mathrm{sys}}(P)$, active GUI shell multiplicity $N_{\mathrm{shell}}(W \cup P)$, and parameter-specification entropy $\mathcal{U}_{\theta}(P) \in \{0, 1\}$ ($\mathcal{U}_{\theta}=0$ iff closed-form equations $f(\mathbf{x};\boldsymbol{\theta})$, clamped domains, and `<= 24,576 B` cartridge slots are sealed). Under `< 4096 MiB` container ceiling $M_{\max}$, coding-department admission holds iff:

$$
\operatorname{Admit}_{\mathrm{code}}(P) \iff \Bigl(M_{\mathrm{link}}(P) \le 0.55\,M_{\max}\Bigr) \;\land\; \Bigl(H_{\mathrm{sys}}^{\mathrm{headless}}(P) = 0\Bigr) \;\land\; \Bigl(N_{\mathrm{shell}}(W \cup P) \le 1\Bigr) \;\land\; \Bigl(\mathcal{U}_{\theta}(P) = 0\Bigr)
$$

When $\neg\operatorname{Admit}_{\mathrm{code}}(P)$ (for example $M_{\mathrm{link}}(\mathrm{GPUI}) \approx 9200\text{ MiB} > 2252\text{ MiB}$, $H_{\mathrm{sys}}^{\mathrm{headless}}(\mathrm{Tauri/WebKit2GTK}) > 0$, or $\mathcal{U}_{\theta}(P) = 1$), routing $P$ to off-sandbox conversational Chat R&D saves $\Delta C = K \cdot (c_{\mathrm{fixed}} + c_{\mathrm{edit}})$ wasted compile-trial seconds in the coding container while preserving monotonic Lyapunov descent $\mathcal{V}(S^{(e+1)}) < \mathcal{V}(S^{(e)})$ on active pure-Rust queues.

## 9. Patrol-Receipt Ledger Compaction & Compiler-Verified Hash Continuity

Let $\mathcal{R}_t = \{r_1, \dots, r_N\}$ denote sharded 4-block patrol and fix checkpoint files accumulated across container-drop epochs, where $N \gg 1$ grows monotonically with receipt sequence $q_t$ while stale block reports $\{b \in r_k : H(m_b, W_t) \ne h_b\}$ become replay no-ops. Compaction operator $\mathcal{K}(\mathcal{R}_t, W_t)$ maps $\mathcal{R}_t$ idempotently onto a single ledger $L_t$ (`COMPACTED_PATROL_LEDGER.json`) satisfying $|\mathrm{files}(L_t)| = 1$, $A(L_t) = A(L_{t-1}) + |\mathcal{R}_t^{\mathrm{new}}|$, $q(L_t) = \max(q_{t-1}, \max_{r \in \mathcal{R}_t} q(r))$, and $C_{\mathrm{closed}}(L_t) = C_{\mathrm{closed}}(L_{t-1}) \cup C_{\mathrm{closed}}(\mathcal{R}_t)$. Under a compiler- and test-verified transition $W_t \xrightarrow{\mathrm{compile+test}} W_{t+1}$, patrolled indicator $\pi(b, W)$ obeys continuity on previously patrolled rooms and dedicated test suites while preserving Law-14 scout honesty on unwalked production modules $U_{\mathrm{prod}}$:

$$
\pi(b, W_{t+1}) = \begin{cases}
1 & \text{if } \pi(b, W_t) = 1 \;\lor\; \mathrm{role}(m_b) = \mathrm{test\_or\_example}, \\
0 & \text{if } b \in U_{\mathrm{prod}}(W_t),
\end{cases} \qquad U\bigl(W_{t+1}\bigr) \le U\bigl(W_t\bigr)
$$

eliminating the non-terminating Rung-5A re-patrol cycle ($\Delta U_{\mathrm{verified}} = 0$) while maintaining strict Lyapunov descent $U(W_{t+1}) + F_{\mathrm{open}}(W_{t+1}) \le U(W_t) + F_{\mathrm{open}}(W_t)$. Moreover, stage scheduler $\Sigma(W_t, C_t)$ enforces strict two-pass separation and an absorbing green-stop fixed point: while read-only Clipboard Walk $C_t$ is active ($0 < c_t < R_t$) and zero red-line build/topology blockers exist, $\Sigma(W_t, C_t) = \mathrm{Slot}_2(\mathrm{Pass1\_LogOnly})$ finishes all $R_t$ rooms before transitioning to $\mathrm{Slot}_1(\mathrm{Pass2\_QueueDrain})$; once $c_t = R_t > 0$, $F_{\mathrm{open}}(W_t) = 0$, and native seal $\mathcal{G}(W_t) = 1$, $\Sigma(W_t, C_t) = \mathrm{Slot}_0(\mathrm{HaltAutomatedPatrol})$, preventing post-convergence nitpick drift.

## 10. Ignition-Card Context-Tax Bound & Lighter-Model Coupling Quarantine

Let $B_{\mathrm{boot}} = \sum_{d \in \{\text{AGENTS}, \text{.agents/AGENTS}, \text{GEMINI}\}} |d|$ denote passive boot-card bytes prepended on every coding turn inside effective high-precision working memory $M_{\mathrm{eff}}$, and let $\kappa(m)$ denote the multi-hop caller coupling degree of target module $m$. Requiring $|d| \le B_{\max} = 4096\text{ B}$ maximizes active code-attention headroom $M_{\mathrm{code}} = M_{\mathrm{eff}} - B_{\mathrm{boot}} - |B_{\mathrm{cartridge}}|$, while partitioning model stations by coupling capacity $C_{\mathrm{model}}$ enforces $\mathrm{AllowProdEdit}(\text{model}, m) = \mathbf{1}[C_{\mathrm{model}} \ge C_{\mathrm{frontier}}]$, confining lighter models ($C_{\mathrm{model}} < C_{\mathrm{frontier}}$) to zero-edit read-only scouting ($\Delta W_{\mathrm{prod}} = 0$) where multi-hop compile panic probability is identically zero.

## 11. Pre-Flight Cassette Triad Gate, Disk-Backed Toolchain `shmem` Reclaim, Dual-Meter Breathing-Room Legs & Two-Tier Deep Logic Falsification

For an incoming Stateless Cassette $P = \langle \mathcal{O}_0, \mathcal{O}_1, \mathcal{O}_2, \mathcal{O}_3 \rangle$ authored over snapshot $S_t$ (`RND_REPO_SNAPSHOT.json`, $|S_t| \le 24576\text{ B}$), in-memory projection $\widehat{W} = \mathcal{T}(W_t, P)$ passes `verify-cassette` iff every surgical search anchor $a_k \in \mathcal{O}_2$ satisfies $\operatorname{count}(a_k, \widehat{W}^{(k-1)}) = 1$ (or $\operatorname{Applied}(o_k, W_t) = 1$), every new leaf module $f \in \mathcal{O}_1$ obeys $|f| \le 24576\text{ B}$, every projected Rust module $\widehat{m} \in \widehat{W}$ obeys $|\widehat{m}| < 46080\text{ B}$ with $\Delta B_{\mathrm{panic}}(\widehat{m}) = 0$, and domain changes satisfy $\operatorname{Triad}(P) = \mathbf{1}[\Delta \text{MathSpec}(P) \land \Delta \text{LeafCode}(P) \land \Delta \text{ProofTest}(P)]$. Evacuating `/tmp/rustup` onto disk-backed `/var/tmp/rustup` reclaims $\Delta M_{\mathrm{shmem}} \approx 1.95\text{ GiB}$ inside $4\text{ GiB}$ sandboxes while `.aiexclude` shields $\sum_{b \in \mathcal{B}_{\ge 64\text{KiB}}} |b|$ of non-code blobs. Partitioning Tier-A rooms into Scan Legs $L_j$ obeying $\sum_{r \in L_j} |r| \le B_{\max}(M_{\mathrm{avail}}) \in \{360\text{ KiB}, 560\text{ KiB}\}$ and $|L_j| \le R_{\max}(M_{\mathrm{avail}}) \in \{36, 56\}$ bounds per-leg token load while `CONTINUITY_BATON.json` preserves monotonic full-scan count $C_{\mathrm{full}}(t+1) = C_{\mathrm{full}}(t) + \mathbf{1}[\text{PassComplete}_{t+1}]$. Finally, Law 23 eliminates multi-room rubber-stamp false negatives by gating `[Slot 0]` convergence on Tier-B single-file falsification $\forall m \in \mathcal{M}_{\mathrm{prod}}: V_{\mathrm{deep}}(m, h(m)) = \mathbf{1}[|v_{\mathrm{sym}}| \ge 24 \land |v_{\mathrm{tail}}| \ge 24 \land |v_{\mathrm{bnd}}| \ge 24 \land \operatorname{Unique}(v_{\mathrm{sym}}, v_{\mathrm{tail}}, v_{\mathrm{bnd}}) \land \operatorname{AnchorExists}(p_m, W_t)]$, dispatched in descending stateful risk order $\rho(m)$. Law 24 groups each primary target $m^\star$ into one bounded Causal-Thread Bundle $\mathcal{B}(m^\star) = \{m^\star\} \cup \operatorname{Top}_{\le 3}(\mathcal{T}_{\ge 2}(m^\star) \cup \mathcal{C}(m^\star))$ ($|\mathcal{B}(m^\star)| \le 4$) completed in $T_{\mathrm{bundle}} \in [16, 22]\text{ min} < T_{\mathrm{compact}} \approx 25\text{ min}$, evaluates structural ceilings on executable production code lines $L_{\mathrm{exec}}(m) \le L_{\mathrm{soft}} + 120$ while enforcing comment preservation $\Delta L_{\mathrm{comment}}(m) / L_{\mathrm{comment}}(m_0) > -0.15$ on unsplit repairs, shields disk-backed `cargo/git/db` whenever $\sum_{\ell \in \mathcal{L}_{\mathrm{lock}}} N_{\mathrm{git+}}(\ell) > 0$, and enforces zero browser-process spawn ($N_{\mathrm{browser}} = 0$) on static telemetry HTML. Law 25 eliminates self-graded completion bias via isolated `/tmp` smoke-alarm mutation kill ratio $K_{\mathrm{salt}}(c) = |\{m_j \in \mathcal{S}_c : \mathcal{T}(c[m_j]) = \mathrm{FAIL}\}| / |\mathcal{S}_c|$ and dark public-control count $D_{\mathrm{pub}}(W_t)$, cycling $\mathrm{Stage}_1(\text{Hygiene}) \to \mathrm{Stage}_2(\text{Breaker}) \to \mathrm{Stage}_3(\text{Fixer})$. Law 26 partitions workspace crates into topological closure $\mathcal{R}_1 = \{c : \mathrm{deps}(c) \subseteq \mathcal{R}_1\}$ (sub-second `rustc` + pre-linked `.rlib` fast-lane), $\mathcal{R}_2$ (headless adapters satisfying $\mathrm{deps}(c) \cap \{\text{egui}, \text{eframe}, \text{craft-ui}*\} = \emptyset$), and $\mathcal{R}_3$ (thin UI shells where $\le 10$-line repaint wires are deprioritized, UI-wiring-pinned bridges repair in place, and stranded pure kernels peel on repair into $\mathcal{R}_1$ via `pub use`).

