# CraftRig — Universal Epistemic Convergence Doctrine & Pluggable Discipline Architecture

This manual defines the immutable **Epistemic Logic** of **CraftRig** alongside the pluggable **Discipline Cartridge** boundary, operating identically across Google AI, OpenAI ChatGPT/Codex, xAI Grok, and future frontier models on any codebase or domain.

## Core Architectural Split: Epistemic Logic vs. User Discipline

1. **Epistemic Logic (`craft-rig/` Engine — Immutable Across All Domains)**: Governs *how truth, progress, and convergence are proven* — reproducible breaking inputs, Lyapunov tier batching, four-substep compilable bookmarks, orthogonal OOM down-shifting, root-pinned dead-code reachability, anti-flattery Merkle-oracle witnesses, and the perpetual `[1]..[6]` End-of-Action Prompt Menu paired with a deterministic **Recommended Next Stage (`[Slot N]` + 1-line rationale)**.
2. **User Discipline (`DISCIPLINE.md` & `craft-rig.json` Cartridge — Owned by the Creator)**: Governs *what philosophical, architectural, language, and human sensory laws define quality for this creator and domain* (whether pure `#![forbid(unsafe_code)]` Rust with 3-pane UI spokes and human ear sign-off, bare-metal `no_std` C/Rust firmware with oscilloscope jitter sign-off, ECS game engines, or narrative film pipelines).
3. **Next-Project Admission Gate & `<= 250`-Line Ceiling**: Never log file-specific bug fixes or session diaries in `DOCTRINE.md`. Amend `DOCTRINE.md` in place (`<= 250` lines) **only** for domain-independent epistemic laws passing the Next-Project Test; compile creator- or domain-specific convictions into `DISCIPLINE.md` and `craft-rig.json`.

## The Twelve Universal Epistemic Laws

### Law 1 — Vendor-Neutral Capability Rungs & Single `AGENTS.md` Entrypoint
- **Model Failure Mode**: Tying instructions to one vendor's model names or proprietary sandbox tools breaks continuity when switching or cross-checking across Google AI, ChatGPT, and Grok.
- **Invariant**: Address execution modes strictly by four universal capability rungs — **Rung 1 Scout** (`--rung scout`, read-only `400`-line room patrol), **Rung 2 Mason** (`--rung mason`, bounded unsealed fixes), **Rung 3 Integrator** (`--rung integrator`, UI doorknobs, manifests, spoke splits), and **Rung 4 Sealer** (`--rung sealer`, deep domain math, adversarial audits, SHA-256 ratchet seals) — routed through root `AGENTS.md` with all state on disk.
- **Mechanical Referee**: `craft-rig status` and `craft-rig.json` operate purely on UTF-8 files and standard CLI exit codes.

### Law 2 — Archaeological Discipline Calibration & Live Correction Compilation
- **Model Failure Mode**: Generic AI harnesses preach foreign coding styles at experienced creators, or let a creator's mid-project corrections fade out of chat memory twenty turns later.
- **Invariant**: On Day 0 (or when pointed at a reference repo), run `discover-discipline` to infer languages, safety habits, and workspace boundaries from disk and ask three Socratic Calibration Questions (*Red Lines*, *Architectural Plug-In Seam*, *Human Sensory Ground-Truth Gate*). Whenever the user corrects a model mid-project, compile that correction immediately into one of four declarative cartridge predicates (`forbidden_file_suffixes`, `banned_prod_patterns`, `forbidden_layer_imports`, `human_sensory_gates`).
- **Mechanical Referee**: `craft-rig discover-discipline` and `craft-rig audit-discipline` (`DisciplineCartridge::apply_compiled_correction`).

### Law 3 — Uninterrupted Creative Intake, Perpetual `[1]..[6]` Prompt Menu & Mandatory Post-Pass Recommendation
- **Model Failure Mode**: Bureaucratic harnesses block human creative flow upfront, hide full-codebase inspection once room hashes match, trigger multi-chunk monolith-shattering panics, or dump raw menu choices at turn end without advising the creator which stage advances convergence safest next.
- **Invariant**: Build the user's new idea wholeheartedly first without gatekeeping. End **every** pass with (a) the six-slot model-agnostic **Prompt Menu** (`[1]` Active Priority Blocker, `[2]` On-Demand Clipboard Walk across `<= 8` `400`-line rooms with zero source edits, `[3]` Calm One-Aisle Shopkeeper Upkeep capped at `<= 1` `200..400`-line leaf-spoke peel + `<= 3` Easy cards + `<= 5` dead helpers while parking Medium/Hard math untouched, `[4]` Deep Single-Crate Hardening, `[5]` Time-Sliced Workspace Verification & Scoreboard Seal, `[6]` Bookmark Schedule & Build New R&D Idea or Compile Discipline Rule) **and** (b) an explicit **`Recommended Next Stage: [Slot N]` + 1-line live rationale** so steering takes a single digit `1..6` with immediate epistemic clarity.
- **Mechanical Referee**: `build_prompt_menu_v08`, `recommend_next_stage_v08`, `start-clipboard-walk` / `clipboard-next`, and `shopkeeper-plan` emitted automatically across `status`, `verify-green`, and `CLOUD_BUILD_SCOREBOARD.html`.

### Law 4 — Preemptible `interrupt_stack` & Two-Tier Post-Update Cascade
- **Model Failure Mode**: Major updates silently break downstream invariants forty files away or derail an active repository patrol permanently.
- **Invariant**: Push major updates onto `interrupt_stack`, freezing the steady-state cursor on disk. Slice updates spanning `> 4` files or `> 600` lines into `<= 4`-file vertical bites, run **Tier A Midterm Blast-Radius Alignment** first (discipline cartridge check, UI doorknobs, manifests, twins, Help docs), then run **Tier B Full-Codebase Iterative `Patrol -> Fix -> Re-Patrol`** until zero new breaking-input cards appear, and automatically pop back to the saved cursor.
- **Mechanical Referee**: `decide_priority_stage` (`ActiveInterruptBite` $\succ$ `DisciplineViolationRepair` $\succ$ `MidtermDoorknobAlignment` $\succ$ `AntiWebSpokeSplit` $\succ$ `PatrolUnreadRooms` $\succ$ `DrainQueues` $\succ$ `SafeDeadCodeTidy` $\succ$ `ConvergedGreen`).

### Law 5 — `400`-Line Proof-of-Reading Patrol & The `No-Crime, No-Edit` Law
- **Model Failure Mode**: Models skim large modules while claiming complete coverage, or invent subjective style refactors that cause oscillation and regressions.
- **Invariant**: Patrol code in nonce-locked `400`-line rooms requiring `>= 2` verbatim source anchors. Every defect card **must** supply a concrete `>= 12`-character `breaking_input`; cosmetic refactor cards are illegal.
- **Mechanical Referee**: `validate_breaking_input_card` and durable room-anchor checkpoint verification.

### Law 6 — Constrained Tier Batch-Size Gradient (`Easy -> Medium -> Single-Hard`)
- **Model Failure Mode**: Bundling multiple coupled hard problems into one pass triggers exponential joint failure ($s^b$) and intractable fault bisection (`2,459x` expected cost explosion at $b = 10, s = 0.45$).
- **Invariant**: Drain **Easy** (`TIER_1`) cards first in RAM-safe batches (`7..9`), then **Medium** (`TIER_2`) cards in crate slices (`2..3`), and lock **Hard** (`TIER_3`) cards strictly to **`batch_size = 1`**.
- **Mechanical Referee**: `optimal_tier_batch_size` and `craft-rig optimal-batches`.

### Law 7 — Four-Substep Bookmarks, Orthogonal OOM Down-Shifting & Hypothesis Contraction
- **Model Failure Mode**: Timeouts leave half-typed syntax on disk; `4 GB` OOM kills repeat infinitely or burn logical strikes; fresh sessions repeat Attempt 1 from amnesia.
- **Invariant**: Crunch each single Hard card across four compilable bookmarks (`A: FailingReproTest`, `B: IsolatedCoreFix`, `C: CallerAndTwinSync`, `D: FullGateAndSeal`). Sentinel `compile_in_flight.lock` separates `4 GB` OOM kills (`0` logical strikes, auto-down-shifting `G0 -> G1 -> G2 -> G3` standalone micro-harness) from logical falsifications hashed into `falsified_ledger` (shrinking $N$ candidates in $\le N$ tries and escalating after two strikes without stalling the queue).
- **Mechanical Referee**: `HardCardCruncher::recover_on_resume` and `check_not_already_falsified`.

### Law 8 — Comment- & String-Immune UI Doorknob Verification
- **Model Failure Mode**: Models build backend engines while leaving UI controls disconnected, shimmed with `allow(dead_code)`, or matched only inside comments, string literals, or tests.
- **Invariant**: Every user-facing capability requires non-test production UI call sites verified on comment/string-stripped, brace-balanced code plus automated behavioral handler tests mutating live state.
- **Mechanical Referee**: `craft-rig audit-doorknobs` (`verify_ui_doorknobs_balanced`).

### Law 9 — Root-Pinned Reachability Closure for Safe Dead & Zombie Code Tidying
- **Model Failure Mode**: Compilers ignore unreachable `pub` items inside internal workspace libraries (`D1` `PhantomPublicOrphan`) and superseded `v0`/`v1` code kept alive solely by old tests (`D2` `TestOnlyZombie`), while naive sweeps delete brand-new Bite-1 engines before Bite 2 wires UI controls.
- **Invariant**: Compute production reachability $\mathcal{R}^*(G, \mathcal{E}_0)$ from binary, FFI, open-SDK, wired-UI, and active `staged_doorknobs` roots ($\mathcal{E}_{\mathrm{staged}}$), protecting in-flight updates while demoting/pruning `D1` orphans, `D3` shims, and user-confirmed `D2` zombies.
- **Mechanical Referee**: `craft-rig audit-tidy` (`scan_workspace_dead_code_candidates`).

### Law 10 — Anti-"Charlotte's Web" Hub-and-Spoke Topology
- **Model Failure Mode**: Appending every feature onto central hubs breeds `7,000`-line monoliths and sideways spoke-to-spoke webs.
- **Invariant**: Enforce zero sideways spoke imports ($\tau_{\mathrm{web}} = 0$), `1,200`-line soft warnings, and `1,800`-line hard ceilings on new modules (with non-increasing ratcheted budgets on grandfathered monoliths).
- **Mechanical Referee**: `audit_spoke_ceilings_and_sideways_web`.

### Law 11 — Host-Filesystem Persistence & Single-Target Memory Hygiene
- **Model Failure Mode**: Volatile shell-only edits vanish on container resets, and workspace-wide builds OOM `4 GB` `tmpfs` sandboxes.
- **Invariant**: Persist edits to disk before compiling, test one target per command, purge temporary build directories in the same call, and guard `>= 12 GiB` link targets on `4 GB` hosts with headless API-contract proofs.
- **Mechanical Referee**: Single-crate memory guards and `MemTotal` detection.

### Law 12 — Anti-Flattery Machine Witness & Human Sensory Sign-Off Protection
- **Model Failure Mode**: RLHF-trained models flatter users with premature green claims, weaken test tolerances, or mark human sensory gates (`ear_listening`, `visual_frame_review`) as passed.
- **Invariant**: Strip LLM prose of green-declaration authority. Lock oracle files under SHA-256 ratchets, block model auto-pass on `human_sensory_gates`, maintain negative-control canaries, and require `craft-rig verify-green` to mint `CRAFT_RIG_CONVERGED_GREEN`.
- **Mechanical Referee**: `craft-rig verify-green` (`mint_machine_green_witness` + `audit_workspace_against_discipline`).

### Law 13 — Stateless Cassette Paging, `/var/tmp` RAM Guard & Read-Only Stage-1 Friction Telemetry
- **Model Failure Mode**: Oversized multi-file prompts degrade model attention past `24 KiB`; `CARGO_TARGET_DIR=/tmp/...` exhausts `4 GiB` RAM-backed `tmpfs` and triggers silent container OOM recycles; unguided self-editing harnesses reward-hack tests or bloat repository instruction files when trying to self-heal mid-shift.
- **Invariant**: Auto-redirect `/tmp/...` Cargo targets onto disk-backed `/var/tmp/craftrig-gate-target` on `< 6 GiB` hosts; slice `> 24 KiB` prompts into four topological phases reconciled statelessly against live disk target files (`craft-rig cassette-next`); stamp pre-gate `in_flight_gate.json` OOM markers plus sharded `< 2 KiB` two-tier `FNV-1a` friction receipts (`craft-rig log-friction` for outer UI tool failures, filtering benign `exit 75`/`rg`/`git diff` exits and tracking compiled-token oscillations vs. monotonic compiler progress); and keep Stage-1 diagnostic clustering (`Menu Slot [7]`: `craft-rig friction-report` -> `craft-rig/RIG_REFINEMENT_REPORT.md`) strictly human-chosen and `.rs` Merkle-locked read-only for Stage-2 chat R&D.
- **Mechanical Referee**: `friction_telemetry`, `friction_history_ring`, `friction_observer_and_drag`, `friction_report_renderer`, and `prompt_cassette_interceptor`.

### Law 13B — Durable 64-Entry Git-Tracked Friction Notebook & Full Local-vs-CI Gate Parity
- **Model Failure Mode**: Storing friction receipts exclusively inside gitignored `craft-rig/.runtime-telemetry/` wipes failure telemetry across ephemeral container resets and `git push` boundaries (`0` receipts visible to `craft-rig friction-report`), while omitting `--no-default-features` workspace Clippy and headless Tauri unit-test execution allows feature-gated unused imports and corrupt-fixture panics to pass locally and fail GitHub Actions.
- **Invariant**: Keep transient lock and strike files (`in_flight_gate.json`, `ticket_observer.json`) untracked inside `.runtime-telemetry/`, mirror recorded `FrictionReceipt` snapshots into bounded 64-entry git-tracked `craft-rig/FRICTION_HISTORY_RING.jsonl` with monotonic sequence continuity across container resets, execute `--no-default-features --no-deps` Clippy automatically on workspace member packages declaring non-`std` default features, and run `cargo test --no-default-features -- --test-threads=1` on headless Tauri manifests.
- **Mechanical Referee**: `friction_history_ring` (`append_friction_receipt_to_durable_ring`, `discover_workspace_no_default_feature_packages`, `build_headless_unit_test_invocation_for_manifest`) and `container_diet`.

### Law 14 — Five-Gate Bayesian Readiness, Hash-Locked Room Decay & Anti-Goodhart Scout Blindness
- **Model Failure Mode**: Stuffing static line-count files into `done / (done + visible_open)` inflates completion above `95%` when over half of 400-line rooms remain unwalked; rubber-stamping edited files `patrolled: true` hides post-fix regressions; and showing completion percentages to a read-only scout incentivizes under-reporting bugs.
- **Invariant**: Score readiness across five non-compensatory stage-enveloped gates (`G0` structural + `46,080`-byte viewer cliffs, `G1` live-SHA room scan coverage with `0.5` decay on edited hashes, `G2` Gamma-Poisson + `15%` multi-pass rework Bayesian ticket convergence so filing expected defects never reverses progress, `G3` real-signal hard stress suites, and `G4` Law-12 `85.0%` pre-human-sensory ceiling), stop rubber-stamping unwalked or SHA-edited rooms in `reconcile-baton`, and blind Slot `[2]` scout prompts to readiness scores.
- **Mechanical Referee**: `honest_readiness_thermometer`, `baton_reconciler`, and `cruncher_menu_v09`.

### Law 15 — Sealed Challenge-Contract Comparator & 4-Tier Rock-Pile Dependency Stratification (`v1.6.0`)
- **Model Failure Mode**: While Stations 1–3 are physically caged, a sole production editor (Station 4 / Carbon) facing a stubborn compile or test failure can quietly mutate a public function signature, weaken an inline `#[cfg(test)]` tolerance, or introduce `todo!()` / `#[allow(dead_code)]` escape hatches; meanwhile, binary `"test"` vs. `"production"` labels fail to distinguish `0`-importer outer-rim leaves from `>= 7`-importer foundation stones.
- **Invariant**: Seal comment/string-stripped public Rust signatures, inline test-assertion digests, and per-file escape-hatch counts inside `craft-rig/CHALLENGE_COMPARATOR_LOCK.json` (`craft-rig lock-challenge`), rejecting any Station-4 edit that mutates locked contracts, weakens inline assertions, increases legacy escape hatches, or introduces non-zero escape hatches on new modules (`craft-rig verify-challenge`); and partition every workspace module by inbound production fan-in into `L0_LOAD_BEARING_CORE` (`>= 7`), `L1_SUBSYSTEM_SPINE` (`3..=6`), `L2_ADAPTER_BRIDGE` (`1..=2`), and `TOP_ZERO_AVALANCHE_OUTER_RIM` (`0` or test) inside `craft-rig/ROCK_PILE_STRATA.json` (`craft-rig audit-strata`).
- **Mechanical Referee**: `challenge_comparator`, `rock_pile_strata`, and `cli_v11_cartridges`.

### Law 16 — AI-Sandbox Dependency Footprint Admission Gate & Chat-R&D Department Offload
- **Model Failure Mode**: Pulling heavy unversioned Git-monorepo UI frameworks (`gpui`, `6-12+ GiB` peak linker RSS) triggers `SIGKILL` (`exit 137`) inside `< 4 GiB` coding containers and forces high-RAM skip rules that blind coding agents; adding dual-runtime WebView wrappers (`tauri`, `wry`, `webkit2gtk`, `WebView2`) splits types across Rust JSON IPC strings + HTML/JS DOM + missing container C/C++ sysroots and funnels `< 4 GiB` sessions into dead-end wrapper upkeep; and improvising uncalibrated multi-parameter transfer functions inside a coding agent wastes sandbox compile cycles across `400`-line rooms and `24 KiB` cassettes.
- **Invariant**: Enforce a single-language versioned pure-Rust footprint (`< 2.0 GiB` peak RSS under `CARGO_BUILD_JOBS=1`, single native UI shell with `--no-default-features` headless widget tests, `0` forbidden WebView/monorepo/unguarded-`-sys` crates). Whenever a proposed dependency or uncalibrated parameter-function question violates this envelope, reject active coding intake (`OUTSIDE_AI_CODING_DEPARTMENT_SEND_TO_CHAT_RND`), suggest concrete pure-Rust workarounds, and emit `craft-rig/CHAT_RND_ESCALATION_BRIEF.md` so the creator fleshes out closed-form equations and `<= 24 KiB` cartridge contracts in conversational Chat R&D without stalling active pure-Rust coding shifts.
- **Mechanical Referee**: `craft-rig audit-footprint` (`dependency_footprint_advisor`, `cli_v16_footprint`, `--propose`, `--write-brief`, `--enforce`) wired into `status` and `verify-green`.

### Law 17 — Monotonic Patrol-Receipt Compaction, Two-Pass Read-Only Scan & Automatic Green-Stop Convergence
- **Model Failure Mode**: Leaving every historical 4-block patrol receipt (`docs/patrol_checkpoints/ticket_NNNN.json`) as an individual file accumulates hundreds of stale JSON files (`ticket_0700+`); wiping `patrolled: true` back to `false` after compiler-verified edits or `cargo fmt` forces duplicate boomerang re-reads (`ticket_0698`..`ticket_0700` re-reading `ticket_0696`..`ticket_0697`); interrupting an active Stage-2 Clipboard Walk mid-scan as soon as Pass 1 logs an easy ticket scrambles read-only inspection with mid-scan code edits; recommending another fresh Clipboard Walk after `100%` of rooms are walked with `0` open tickets invites endless AI nitpick drift; and measuring compiled-token `.rs` deltas during a zero-edit Read-Only Walk logs false `WRAPPER_ANCHOR_OR_READ_STALL` echoes.
- **Invariant**: Fold completed `ticket_*.json` and `fix_*.json` checkpoints into one deterministic `docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json` (`craft-rig compact-patrol` and `### CompactPatrol:`), refresh `FLEET_BATON.json` and `CLIPBOARD_WALK.json` room hashes in place across compiler-verified edits, finish `100%` of any active Pass-1 Read-Only Clipboard Walk (`Slot 2`) before Pass-2 queue repairs (`Slot 1`), emit `[Slot 0] FULL_SYSTEM_SCAN_CONVERGED_GREEN_HALT_AUTOMATED_PATROL` once a full scan finishes with `0` open debt and a verified green native seal, and suppress passive wrapper-stall echoes during active read-only walks.
- **Mechanical Referee**: `patrol_receipt_compactor`, `cruncher_stage_recommender`, `cruncher_menu_v09`, `shopkeeper_and_clipboard`, `baton_reconciler`, `friction_observer_and_drag`, and `prompt_cassette_interceptor`.

### Law 18 — Minimal `<= 4 KiB` Ignition Boot Cards & Lighter-Model Outer-Rim Quarantine
- **Model Failure Mode**: Treating `AGENTS.md` / `.agents/AGENTS.md` as an ever-growing prose rulebook (`17+ KiB`) taxes model working memory on every turn, silently drops out of attention mid-session, and rots out of sync with compiled gates; meanwhile, assigning load-bearing production `.rs` repairs or structural edits to lighter models (`Hydrogen`, `Helium`, `Neon`) triggers multi-hop coupling panic once a local patch breaks downstream callers.
- **Invariant**: Cap every repository boot card (`AGENTS.md`, `.agents/AGENTS.md`, `GEMINI.md`) at `<= 4,096 B` (`MAX_IGNITION_BOOT_CARD_BYTES`) as a thin ignition pointer delegating live state and rule enforcement to `craft-rig`, and quarantine lighter models strictly to zero-edit Pass-1 read-only room scouting and isolated outer-rim checks while reserving all Pass-2 production `.rs` repairs and outside-in leaf-spoke peels exclusively for the frontier surgeon station (`Carbon`).
- **Mechanical Referee**: `discipline_compiler::audit_ignition_boot_cards` (`craft-rig audit-ignition --enforce`, enforced automatically inside `craft-rig audit-discipline` and surfaced in `craft-rig status`).
