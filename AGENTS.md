# VectraCraft VX (Vector Exchange) — Vendor-Agnostic Frontier Agent Contract (`AGENTS.md`)

This repository separates **Universal Epistemic Convergence Logic** ([`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md)) from **Creator Engineering & Licensing Discipline** ([`DISCIPLINE.md`](./DISCIPLINE.md), [`LICENSE`](./LICENSE), [`LICENSE-COMMERCIAL.md`](./LICENSE-COMMERCIAL.md), and [`craft-rig.json`](./craft-rig.json)). Every model vendor (Google AI, OpenAI Codex/ChatGPT, xAI Grok, DeepSeek, local Rust agents) reads this single root contract.

## 1. Mandatory Startup & 45-Minute Marathon Sequence

1. Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` once at the start of every turn.
2. Read [`DISCIPLINE.md`](./DISCIPLINE.md), [`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md), [`.agents/AGENTS.md`](./.agents/AGENTS.md), and [`STATE.json`](./STATE.json).
3. Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- status` (`< 50 ms`).
4. **45-Minute Marathon Auto-Chaining (`Bite Size != Session Length`)**: Keep each individual Bite small (`<= 3–4` files persisted to disk before compiling, deleting `/tmp/*-target` in the same shell call so container RAM stays `< 2.2 GiB`), yet **never quit early at 13 minutes**—whenever `craft-rig status` prints `MARATHON PACING : AUTO_CHAIN_CONTINUE` (`elapsed < 45m`, `MemAvailable >= 1800 MiB`, and `ACTIVE STAGE != ConvergedGreen`), immediately auto-chain the next Slot `[1]` Bite inside the same turn! Yield the `[1]..[4]` Prompt Menu to the user **only** on `YIELD_CLEAN_CHECKPOINT` (`>= 45m`), `YIELD_LOW_RAM_SAFETY`, or `YIELD_CONVERGED_GREEN`.

## 2. Local CraftRig Binding Table for VectraCraft VX

| Universal CraftRig Layer | VectraCraft VX Concrete Binding |
| :--- | :--- |
| **Desktop & SDK Brand Split** | Free interactive creator workstation: **`VectraCraft`** (`apps/vectracraft-gpui`) · Paid downstream corporate SDK & pipelines: **`VectraCraft VX (Vector Exchange)`** (`LICENSE-COMMERCIAL.md`, `polar.sh`, `vc_codec::vx_license_and_provenance`) |
| **Headless Spine Crates** | `crates/vc-codec`, `crates/vc-core`, `crates/vc-reperform`, `crates/vc-instruments`, `crates/vc-qa`, `vectracraft-mono` |
| **Isolated Verification & UI Crates** | `apps/vectracraft-gpui` (sole desktop), `research/vectracraft-causal-lab` (Track B causal lab), `src-tauri` (mobile shell), `craft-rig` (`MIT OR Apache-2.0` steward) |
| **Canonical Governance Gates** | `node scripts/verify-research-docs.mjs`, `node scripts/verify-source-manifest.mjs`, `node scripts/verify-gpui-and-mirror-hygiene.mjs`, `node scripts/verify-ui-wiring.mjs`, `node scripts/fleet-relay.mjs status` |
