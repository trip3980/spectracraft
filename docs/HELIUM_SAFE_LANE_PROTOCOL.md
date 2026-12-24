# SpectraCraft — Four-Rung Peon-to-Kingpin Graduation Protocol

**Target Repository**: `https://github.com/trip3980/spectracraft` (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`)  
**Dispatch Board**: [`docs/FLEET_BATON.json`](./FLEET_BATON.json) (`schema_version: 2`) · **Ticketed Referee**: [`scripts/fleet-relay.mjs`](../scripts/fleet-relay.mjs)  
**Policy Spine**: [`.agents/AGENTS.md`](../.agents/AGENTS.md) (Rules 1–13) · [`GEMINI.md`](../GEMINI.md) · [`STATE.json`](../STATE.json)

---

## Four-Rung Graduation Ladder (`Hydrogen -> Helium -> Neon -> Carbon`)

Every maximized Google AI Studio Playground profile operates with `1,000,000` output tokens and warm multi-core `target/` caches (`CARGO_BUILD_JOBS=$(nproc)`, `incremental = true`, `codegen-units = 16`). Every shift starts with `node scripts/fleet-relay.mjs status` and clears `100%` of its assigned tier before graduating the baton upward:

| Rung | Active Model Role | Core Assignment & Edit Authority | Mandatory Exit Gate & Handoff Banner |
| :--- | :--- | :--- | :--- |
| **1** | **Gemini Hydrogen** (`gemini-4-hydrogen`, `Thinking: xhigh`) | Night-Watch Security Guard: `0` `.rs` edits and `0` bulk auto-stamping scripts. Pulls 4-block (`<= 1,600`-line) nonce tickets via `issue-ticket`, reads every line via `read_file`, submits real on-disk Rust anchors + unique >= 40-char notes in `docs/PATROL_TICKET_SUBMISSION.json`, runs `checkin`, and routes findings to `TIER_1_PEON`, `TIER_2_STRUCTURAL`, or `TIER_3_KINGPIN`. | Runs continuously until `unpatrolled_blocks == 0` (`100.0%` across all `117` files), deletes scratch submission file, persists `docs/FLEET_BATON.json`, and prints `SHIFT COMPLETE — HAND OFF TO GEMINI HELIUM`. |
| **2** | **Gemini Helium** (`gemini-helium`, `Thinking: xhigh`) | Fast Enforcer & Peon Eliminator: Fixes `100%` of `TIER_1_PEON` cards **directly in `.rs` production and lab code** (`NaN`/`Inf` `.clamp()` guards, domain checks, slice bounds, finite binary decode checks, subnormal flushes, doc-constant drift) with compiled regression tests, plus full-crate crash-test sweeps. Whenever a fix touches `spectracraft-mono/src/*`, runs `node scripts/verify-source-manifest.mjs --write` and persists `spectracraft-mono/SOURCE-SHA256.json` via `write_to_file`. Escalates only `TIER_2_STRUCTURAL` refactors or `Laws 1–34` `TIER_3_KINGPIN` differential equations. | Runs until `open_tier1_peon_cards == 0` and `helium_crate_crash_harvest_complete == true`, sets `needs_hydrogen_resurvey = true`, and prints `SHIFT COMPLETE — HAND OFF TO GEMINI NEON` (or `GEMINI HYDROGEN` if Hydrogen re-survey fires). |
| **3** | **Gemini Neon** (`gemini-4-neon`, `Thinking: xhigh`) | Heavy Lieutenant & Structural Framer: Executes `100%` of `TIER_2_STRUCTURAL` cards (`Slice 4: crates/sc-qa` Waves `4A -> 4B -> 4C`, `> 5,000`-line monolith submodule splits, Track-A/Track-B alignment, and Zed GPUI `seam_09` wiring) with `0` Clippy `-D warnings` and `0` `Laws 1–34` math edits, syncing `spectracraft-mono/SOURCE-SHA256.json`. | Clears all `open_tier2_structural_cards`, persists `SOURCE-SHA256.json` & `docs/FLEET_BATON.json`, sets `needs_hydrogen_resurvey = true`, and prints `SHIFT COMPLETE — HAND OFF TO GEMINI CARBON` (or `GEMINI HYDROGEN`). |
| **4** | **Gemini Carbon** (`gemini-4-carbon`, `Thinking: High`) | The Kingpin (Enters Dead Last): Solves `TIER_3_KINGPIN` deep `Laws 1–34` physics (`.scvec v2` sub-bass loudness & `96 kHz` valley scaling, `96 kHz` Wasserstein multi-res chirp transport, Law-8 6-frame dropout sensitivity, Gate-6 low-`f0` Faraday mains-comb), anti-ghosting mutation-kill ratchet seals, and `evolve_gate` breakthrough rounds. | Clears `tier3_kingpin_queue` and `v1_audit_ratchet` mismatches, syncs hashes, sets `needs_hydrogen_resurvey = true`, and advances toward Rung 5–7 endpoint checks. |
| **5–7** | **Endpoint Verification** (`3×` Zero-Bug + `3×` Plateau) | Post-Kingpin adversarial sweeps (`Gemini Helium` -> `3/3` zero-bug full-codebase sweeps) followed by Lane-2 plateau verification (`Gemini Carbon` -> `3/3` rounds `< 1.15x` speed & `< 0.5 dB` audible gain). | Prints **`PROJECT ENDPOINT REACHED — HALT ALL MODELS FOR ROBERT'S EARS`** so all models stop for final `v18_human_listening` review. |

---

## Core Guardrails (All Rungs)

1. **Pre-Flight Check Before Every Wave**:
   ```bash
   set -euo pipefail
   node scripts/fleet-relay.mjs status
   node scripts/verify-source-manifest.mjs
   node scripts/verify-research-docs.mjs
   node scripts/verify-gpui-and-mirror-hygiene.mjs
   ```
2. **Proof-of-Reading Patrol (`issue-ticket` -> `read_file` -> `checkin`)**: Every Hydrogen `400`-line room checks real Rust identifier anchors inside the exact line window plus unique `>= 40`-character code-specific notes; bulk auto-stamping scripts are strictly forbidden.
3. **Manifest & Persistence Hygiene**: Whenever Helium, Neon, or Carbon modifies `spectracraft-mono/src/*`, update `spectracraft-mono/SOURCE-SHA256.json` via `node scripts/verify-source-manifest.mjs --write` and persist both `SOURCE-SHA256.json` and `docs/FLEET_BATON.json` via `write_to_file`.
4. **Zero-Python & `#![forbid(unsafe_code)]`**: Zero `.py` or `.ipynb` files, zero non-test `.unwrap()` or `.expect()` calls in production/audio code, and `#![forbid(unsafe_code)]` across pure-Rust crates and Track-B stress suites.
5. **Reusable Shift Trigger**:
   ```text
   Run `node scripts/fleet-relay.mjs status` first and execute your active rung strictly inside `.agents/AGENTS.md` Rule 12 and `docs/FLEET_BATON.json`.
   Keep working continuously until your assigned rung clears (`100%`) and `node scripts/fleet-relay.mjs status` advances the baton upward (or prints `PROJECT ENDPOINT REACHED`), then output the exact `SHIFT COMPLETE — HAND OFF TO ...` banner.
   ```
