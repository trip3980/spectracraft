# CraftRig — External Chat R&D, Greenfield Onboarding & Google AI Studio Cassette Protocol (Law 19)

`SPDX-License-Identifier: MIT OR Apache-2.0` · Universal across Google Carbon Chat, Gemini, ChatGPT, Claude, Grok, and Storytold / Craft engineering teams.

## 1. Two-Surface Architecture: Why This File Exists on GitHub

`CraftRig` separates creative engineering into two clean environments so neither model working memory nor human team velocity degrades:

1. **Surface A — Off-Sandbox Chat R&D (Google Carbon Chat / Web LLM Browsing GitHub)**:
   Performs physics and mathematical derivations, boundary-case stress tests, architectural trade-offs, and rulebook design *outside* the coding container, then packages **Prompt + Math + Code + Proof** into **one single Stateless Cassette Markdown document**.
2. **Surface B — In-Sandbox Execution Runner (Google AI Studio / Local CLI)**:
   Reads lean `<= 4,096 B` Law-18 Ignition Boot Cards (`AGENTS.md`, `.agents/AGENTS.md`, `GEMINI.md`), saves the Cassette into `.aistudio/`, runs `craft-rig verify-cassette`, steps `craft-rig cassette-next` in `<= 24 KiB` compilation-safe bites under `CARGO_BUILD_JOBS=1`, finishes any active Pass-1 read-only scan (`[Slot 2]`) before Pass-2 `Carbon` repairs (`[Slot 1]`), and halts automatically on `[Slot 0]`.

## 2. Cold-Start Checklist When Pointed at a GitHub Repository

Whenever a user points a chat session at a GitHub repository containing `craft-rig/`, inspect **two files first** before proposing code or drafting a Cassette:

1. **`craft-rig.json` (Declarative Project Cartridge)**:
   Read `forbidden_file_suffixes` (for example `.py`, `.ipynb`), `banned_prod_patterns` (`.unwrap(`, `.expect(`, `todo!(`, `unimplemented!(`, `dbg!(`), `forbidden_dependency_crates`, `forbidden_layer_imports`, `enforced_doorknobs`, and `max_cartridge_bytes` (`24,576 B` leaf ceiling; `16,384 B` spine ceiling).
2. **`craft-rig/state/RND_REPO_SNAPSHOT.json` (`<= 24 KiB` Single-Read X-Ray)**:
   Read `crate_groups` and `near_ceiling_modules` (`>= 18,432 B` with `headroom_to_24kib` and `headroom_to_46kib`). Whenever a target `.rs` file sits close to `24,576 B` (or `46,080 B` on grandfathered hubs), **do not append inline** — create a new `<= 24,576 B` `Phase 1` leaf `.rs` file and delegate through a thin 3-line call.
3. **Live `HEAD` Anchor Rule**:
   Fetch exact target lines from GitHub `HEAD` before writing any surgical edit block. Never reconstruct `<<<<SEARCH` context lines from approximate memory.

## 3. Exact Stateless Cassette Markdown Grammar & Four-Phase Triad

`craft-rig cassette-next` compiles a single Markdown prompt into four deterministic phases reconciled statelessly against live disk files:

1. **Phase 0 — Manifests, Mathematical Specification & Doorknobs (`Phase0ManifestsAndConfig`)**:
   - Every non-trivial equation, physical law, or threshold researched in chat **must** be written into `docs/MATH_SPEC.md` (or `craft-rig/MATHEMATICAL_SPEC.md` for domain-agnostic `CraftRig` laws) with symbol definitions, units, and domain bounds so derivations never remain trapped in chat history.
   - Register new user-facing entrypoints in `craft-rig.json` (`enforced_doorknobs`) and verify any dependency addition satisfies `craft-rig audit-footprint --enforce`.
2. **Phase 1 — Brand-New `<= 24,576 B` Pure Leaf Modules & Sibling Proof Suites (`Phase1NewLeafModules`)**:
   - Emit `File:` (aliases `Write:`, `Create:`, `CreateFile:`, `NewFile:` also parse) followed by a 4-backtick fenced block containing the complete file (`#![forbid(unsafe_code)]`, zero non-test `.unwrap()` / `.expect()`).
   - Pair every new domain module `<leaf>.rs` with a dedicated sibling `tests_<leaf>.rs` encoding the exact counterexamples and boundary invariants proven during chat R&D.
3. **Phase 2 — Topological `<= 3`-File Surgical Edits (`Phase2CrateSurgicalEdits`)**:
   - Emit `Edit:` (aliases `Patch:`, `Update:`, `Modify:`, `EditFile:` also parse) followed by `<<<<SEARCH`, exact live-disk lines, `====`, replacement lines, and `>>>>REPLACE`.
   - **Three-File Topological Compile Rule (`MAX_FILES_PER_SURGICAL_BITE = 3`)**: Because `cassette-next` groups surgical `.rs` edits into `<= 3`-file bites, every intermediate 3-file bite must leave the crate compilable. Either preserve the existing function signature via a thin wrapper delegating to a new function (`fn foo_with_policy(...)`) or place coupled callee and caller edits adjacent inside the same 3-file tuple.
4. **Phase 3 — Deletions, Patrol Compaction & Final Seal (`Phase3DeletionsAndFinalGate`)**:
   - Emit `Delete:` (`Remove:`, `DeleteFile:`), `MigrateBrand:`, or `CompactPatrol:` (`docs/patrol_checkpoints/COMPACTED_PATROL_LEDGER.json`) as needed.

### Minimal Triad Skeleton (Use 4 Backticks Around Full-File Payloads in Production Cassettes)

```text
## GOOGLE AI STUDIO AUTONOMOUS EXECUTION INSTRUCTIONS (EXECUTE STEP 1 FIRST)
1. Save this entire prompt verbatim to `.aistudio/<FEATURE_SLUG>_CASSETTE.md` via `write_to_file`.
2. Pre-flight validate before editing any workspace source file:
   `CARGO_BUILD_JOBS=1 cargo run --quiet --manifest-path craft-rig/Cargo.toml -- verify-cassette --prompt .aistudio/<FEATURE_SLUG>_CASSETTE.md`
3. Step one `<= 24 KiB` bite at a time until `CONVERGED ON LIVE DISK` prints, then remove `.aistudio/<FEATURE_SLUG>_CASSETTE.md`:
   `CARGO_BUILD_JOBS=1 cargo run --quiet --manifest-path craft-rig/Cargo.toml -- cassette-next`
4. Seal & verify: run single-crate `CARGO_BUILD_JOBS=1 cargo test -p <crate>`, `craft-rig verify-challenge`, `craft-rig emit-rnd-snapshot`, and `craft-rig next-bite` (stopping automatically on `[Slot 0]`).
```

## 4. Greenfield Setup & Five-Workflow Team Onboarding (`craft-rig --help`)

To adopt `CraftRig` in a brand-new repository or onboard a new Craft team member:

1. Copy only the portable zero-dependency engine (`craft-rig/Cargo.toml`, `craft-rig/DOCTRINE.md`, `craft-rig/MATHEMATICAL_SPEC.md`, `craft-rig/CASSETTE_RND_PROTOCOL.md`, and `craft-rig/src/`). Leave project-specific ledgers in `craft-rig/state/` behind.
2. Run `CARGO_BUILD_JOBS=1 cargo run --manifest-path craft-rig/Cargo.toml -- init --project <project-slug>` to scaffold `craft-rig.json`, isolated `craft-rig/state/` ledgers, `<= 4,096 B` Law-18 boot cards, starter `crates/` + `apps/` + `docs/MATH_SPEC.md`, and `craft-rig/state/RND_REPO_SNAPSHOT.json`.
3. Run `CARGO_BUILD_JOBS=1 cargo run --manifest-path craft-rig/Cargo.toml -- --help` at any time to display the Five-Workflow Team Front Door (`init`, `status`/`next-bite`, `verify-cassette`/`cassette-next`, `clipboard-next`/`compact-patrol`, `emit-rnd-snapshot`/`verify-green`).

## 6. Laws 22–23 Breathing-Room Legs, Zero-Amnesia `CONTINUITY_BATON.json` & Anti-Rubber-Stamp Deep Logic Audits

- Full-repository Tier-A surface scanning runs in dual-meter **Breathing-Room Scan Legs** (`<= 560 KiB` / `<= 56` `400`-line rooms per leg, scaling down to `<= 360 KiB` / `<= 36` rooms when `EffectiveAvail < 2,200 MiB`) tracked inside `craft-rig/state/CONTINUITY_BATON.json` (`craft-rig continuity` / `craft-rig leg-checkpoint`).
- Tier-A room walks never rubber-stamp deep logic correctness: **Tier B (`craft-rig/state/DEEP_LOGIC_AUDIT_LEDGER.json`)** dispatches **1 risk-ranked production `.rs` module at a time** to `Carbon` (`craft-rig next-deep-audit`, `3..5` single files per breathing-room leg) and requires a Four-Vector Falsification Receipt (`--symmetry`, `--tail-drain`, `--bounds`, and an on-disk verified `--proof <test_fn_or_ticket_id>`) via `craft-rig record-deep-audit` before `[Slot 0]` green halt unlocks.

## 7. Law 24 Causal-Thread Bundles, Pre-Compaction Pacing (`16..22m`), Code-Only `+120L` Repair Cushion, `cargo/git/db` Shield & Native No-Browser Guard

- `craft-rig next-deep-audit` automatically expands the #1 risk-ranked production module into **one self-contained Causal-Thread Bundle** (`1` primary file + auto-detected undeclared/declared signature twins sharing `>= 2` non-trivial `pub fn`s + top direct callers, capped at `<= 4` files). Audit and repair **one Causal-Thread Bundle per turn** (`~16..22` minutes), record `record-deep-audit` + `leg-checkpoint`, and exit cleanly *before* Google AI Studio's `~25`-minute context-compaction cliff.
- Structural ceilings measure **executable production code lines** (excluding `//`, `///`, `//!`, `/* ... */` comments and blank lines) with a `+120`-line bug-fix grace cushion (`1,320` executable code lines), and `verify-cassette` + `record-deep-audit` mechanically block comment shaving (`> 15%` / `>= 8` lines) on unsplit edits.
- `prune-caches` automatically shields disk-backed `$CARGO_HOME/git/db` whenever any workspace or sub-app `Cargo.lock` declares `git+` packages, and `PURE_NATIVE_RUST_EGUI_NO_BROWSER_VERIFICATION` forbids launching headless Chromium or Playwright on static `craft-rig/CLOUD_BUILD_SCOREBOARD.html`.

## 8. Laws 25 & 26 Zero-Self-Grading Odometer, Three-Ring `.rlib` Fast-Lane `salt-mine` & Peel-on-Repair Triage

- Models NEVER grade their own homework, chop working `<= 1,200L` files down to 400 lines (`400L` is a patrol reading window, not a file-chop target!), or declare the repository "done" while dark `pub fn`s, surviving `/tmp` smoke-alarm mutations, or pending `DEEP_LOGIC_AUDIT_LEDGER.json` modules remain `> 0`.
- Run `craft-rig three-ring`, `craft-rig blind-spots`, and `craft-rig salt-mine --crate <crate>` (which pre-links sibling Ring-1 `.rlib` crates in `/tmp` for sub-second `rustc --test` checks across multi-crate chains like `vx-stage-player` and `vx-system-spine`). Leave `<= 10`-line UI repaint wires in `apps/*-native`, fix `verify-ui-wiring`-pinned bridges in place, and peel repaired stranded pure kernels into Ring 1 with a 1-line `pub use` re-export, closing each `16..22m` leg with `craft-rig odometer` and `"Completed this leg. Run next leg when ready?"`.

