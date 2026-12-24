# SpectraCraft — Four-Model Maximized Playground Fleet & Relay Baton Protocol

**Target Repository**: `https://github.com/trip3980/spectracraft` (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`)  
**Dispatch Board**: [`docs/FLEET_BATON.json`](./FLEET_BATON.json) · **Deterministic Referee**: [`scripts/fleet-relay.mjs`](../scripts/fleet-relay.mjs)  
**Policy Spine**: [`.agents/AGENTS.md`](../.agents/AGENTS.md) (Rules 1–13) · [`GEMINI.md`](../GEMINI.md) · [`STATE.json`](../STATE.json)

---

## Four-Model Automatic Relay & Stop-and-Handoff Contract

Google AI Studio Playground operates four permanent, maximized model profiles with warm multi-core `target/` caches (`CARGO_BUILD_JOBS=$(nproc)`, `incremental = true`, `codegen-units = 16`). Every model starts and ends each wave with `node scripts/fleet-relay.mjs status`:

| Model in Google AI Studio | Exact Job in the Relay | Hard Stop Condition & Automatic Handoff Banner |
| :--- | :--- | :--- |
| **1. Gemini Hydrogen** (`Surveyor & Seal Referee`, `Thinking: xhigh`, `1M` out) | Maps `100%` of live `.rs` files (`122/122`) into `docs/FLEET_BATON.json` via `node scripts/fleet-relay.mjs sync` (persisted via `/fs/write`), audits live SHA-256 ratchet hashes, twin files, links, and pre-flight scripts (`0` `.rs` edits allowed). | Stops the instant `unmapped_or_stale_files == 0` and pre-flight checks pass. Hands off to **`GEMINI CARBON`** if open bug cards or unsealed ratchet hashes exist, **`GEMINI NEON`** if structural splits are queued, or **`GEMINI HELIUM`** for adversarial hunting. |
| **2. Gemini Carbon** (`Master Surgeon & Physics Verifier`, `Thinking: High`, `1M` out) | Repairs every `"open"` card in `docs/FLEET_BATON.json -> open_carbon_bug_cards` (starting with Helium's `17` live reproducers + `seam_09` `transport.rs` re-seal) across Track-A and Track-B twins with `cargo test` + mutation-kill proofs, plus `1` bounded `evolve_gate` breakthrough round when bug cards reach `0`. | Stops the instant `open_carbon_bug_cards == 0`, `mismatched_ratchet_seams == 0`, and `SOURCE-SHA256.json` / `STATE.json` seals are persisted (`needs_hydrogen_resurvey = true`). Outputs `SHIFT COMPLETE — HAND OFF TO GEMINI HYDROGEN`. |
| **3. Gemini Neon** (`Crate Extractor, Monolith Splitter & GPUI Builder`, `Thinking: xhigh`, `1M` out) | Executes queued structural waves in `open_neon_structural_splits` (`Slice 4: crates/sc-qa` Waves `4A -> 4B -> 4C` and `> 3,000`-line monolith submodule splits) + Zed GPUI desktop engineering without altering `Laws 1–34` physics equations. | Stops the instant queued structural split cards compile with `0` Clippy `-D warnings` and are marked `"closed"` (or logs any physics blocker to `open_carbon_bug_cards`), refreshes `SOURCE-SHA256.json`, sets `needs_hydrogen_resurvey = true`, and outputs `SHIFT COMPLETE — HAND OFF TO GEMINI HYDROGEN` (or `GEMINI CARBON` on physics escalation). |
| **4. Gemini Helium** (`100%-Territory Crash-Test Hunter`, `Thinking: xhigh`, `1M` out) | Adversarially probes every unprobed module (`probed_in_active_sweep == false`) across all `122` `.rs` files (`8–384 kHz`, polarity/scale metamorphic traps, DST interleavings, `SCV2` corruption, boundary mutations) without editing production `.rs` code. | Stops at the end of each `100%`-territory sweep: if `bugs_found >= 1`, appends bug cards, resets `consecutive_zero_bug_full_sweeps: 0`, and outputs `SHIFT COMPLETE — HAND OFF TO GEMINI CARBON`; if `0` defects found, increments `consecutive_zero_bug_full_sweeps` (`1/3 -> 2/3 -> 3/3`). |
| **True Project Endpoint** (`3× Zero-Bug Sweeps + Plateau`) | Enforced deterministically by `node scripts/fleet-relay.mjs status` (`0` unmapped `.rs` files, `0` ratchet mismatches, `0` open bug cards, `0` open structural splits, `>= 3` consecutive zero-bug full-codebase sweeps, `>= 3` sub-threshold breakthrough rounds `< 1.15x` / `< 0.5 dB`). | Prints **`PROJECT ENDPOINT REACHED — HALT ALL MODELS FOR ROBERT'S EARS`** so all autonomous code edits stop immediately for human listening sign-off (`v18_human_listening`). |

---

## Core Guardrails (All Models)

1. **Pre-Flight Check Before Every Wave**:
   ```bash
   set -euo pipefail
   node scripts/fleet-relay.mjs status
   node scripts/verify-source-manifest.mjs
   node scripts/verify-research-docs.mjs
   node scripts/verify-gpui-and-mirror-hygiene.mjs
   ```
2. **Multi-Core Warm-Cache Native Rust Discipline**: Retain warm `target/` caches across waves during active multi-hour runs and scale builds with `CARGO_BUILD_JOBS=$(nproc)` under mirrored `incremental = true`, `codegen-units = 16`, `debug = 0` profiles (plus `opt-level = 1` on `[profile.test.package.*]` DSP math crates). Never commit `target/`, `.wav` corpora, PDFs, `.tar.gz`/ZIP archives, or `$HOME/.bun/install/cache` into Git or persistent source trees.
3. **Zero-Python & `#![forbid(unsafe_code)]`**: Zero `.py` or `.ipynb` files, zero non-test `.unwrap()` or `.expect()` calls in production/audio code, and `#![forbid(unsafe_code)]` across pure-Rust crates and Track-B stress suites.
4. **Never Fake Ratchet Passes or Seals**: Never mark `"passes": true` in `STATE.json -> v1_audit_ratchet` without executed `cargo test` symbols and verified mutation-kill proofs. Always persist durable updates (`docs/FLEET_BATON.json`, `STATE.json`, `spectracraft-mono/SOURCE-SHA256.json`, `.rs` modules) via `/fs/write` tools (`write_to_file` / `replace_file_content`).
5. **Reusable 2-Line Daily Shift Trigger**:
   ```text
   Run `node scripts/fleet-relay.mjs status` first and execute your active model shift strictly inside your assigned lane in `.agents/AGENTS.md` Rule 12 and `docs/FLEET_BATON.json`.
   Keep working wave by wave until `node scripts/fleet-relay.mjs status` advances `active_baton_model` away from your model (or prints `PROJECT ENDPOINT REACHED`), then stop immediately and print the exact `SHIFT COMPLETE — HAND OFF TO ...` banner.
   ```
