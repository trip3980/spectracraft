# SpectraCraft — Vendor-Agnostic Frontier Agent Contract (`AGENTS.md`)

This repository separates **Universal Epistemic Convergence Logic** ([`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md)) from **SpectraCraft's Pluggable Creator Discipline Cartridge** ([`DISCIPLINE.md`](./DISCIPLINE.md) + [`craft-rig.json`](./craft-rig.json)) so Google AI, OpenAI ChatGPT/Codex, xAI Grok, and human engineers share one deterministic state machine (with zero `CLAUDE.md` dependence and strict `MITNC-1.0` compliance outside dual-licensed `crates/vc-codec` and `craft-rig`).

## 1. Immediate Turn-Start Orientation

1. Read [`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md) (12 universal epistemic laws, capability rungs `Scout / Mason / Integrator / Sealer`, Next-Project admission gate, and `[1]..[4]` End-of-Action Prompt Menu).
2. Read [`DISCIPLINE.md`](./DISCIPLINE.md) and [`.agents/AGENTS.md`](./.agents/AGENTS.md) (`storytold-pure-rust-artcraft` cartridge, `Laws 1–49` scope, `4 GB` anti-drop discipline, `STATE.json` SHA-256 seam ratchets, and `v18_human_listening` human ear gate).
3. Run the live referees:
   - Zero-Cargo (`< 50 MB` RAM): `node scripts/fleet-relay.mjs recover-after-drop && node scripts/fleet-relay.mjs status`
   - Pure-Rust CraftRig (`< 180 MB` RAM, zero external crates): `cargo run --manifest-path craft-rig/Cargo.toml -- status`

## 2. Local CraftRig Binding Table for SpectraCraft

| Universal CraftRig Layer | SpectraCraft Concrete Binding |
| :--- | :--- |
| Universal Epistemic Logic (`<= 250` lines) | [`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md) & [`craft-rig/MATHEMATICAL_SPEC.md`](./craft-rig/MATHEMATICAL_SPEC.md) |
| Pluggable Creator Discipline Cartridge | [`DISCIPLINE.md`](./DISCIPLINE.md) & [`craft-rig.json`](./craft-rig.json) (`audit-discipline` / `discover-discipline`) |
| `400`-Line Room Patrol & Checkpoints | `node scripts/fleet-relay.mjs` + `docs/FLEET_BATON.json` + `docs/patrol_checkpoints/` |
| Brace-Balanced UI Doorknob & Dead-Code Referee | `cargo run --manifest-path craft-rig/Cargo.toml -- audit-doorknobs` & `audit-tidy` + `node scripts/verify-ui-wiring.mjs` |
| SHA-256 Seam Ratchet & Manifest Integrity | `STATE.json` (`35` sealed files) + `node scripts/verify-source-manifest.mjs` |
| Research, Hygiene & Twin Parity | `node scripts/verify-research-docs.mjs` + `node scripts/verify-gpui-and-mirror-hygiene.mjs` |

## 3. Live Discipline Compilation & End-of-Turn Prompt Menu Rule

1. **Compile User Corrections Into Predicates**: Whenever the user states or refines an engineering conviction mid-project, compile that rule into `DISCIPLINE.md` and `craft-rig.json` (`forbidden_file_suffixes`, `banned_prod_patterns`, `forbidden_layer_imports`, `human_sensory_gates`) rather than leaving the preference in ephemeral chat prose.
2. **Perpetual `[1]..[4]` Prompt Menu**: Never gatekeep a new creative R&D request upfront—build the requested capability first, then end **every** turn with the 4-slot numbered CraftRig Prompt Menu so the user can reply with a single digit `1..4` or copy-paste any option across sessions or models.
3. **55-Minute (1-Hour / `4 GB`) Continuous Marathon Auto-Chaining (`Bite Size != Session Length`)**: Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` at turn start, keep `/tmp/rustup` cached on disk (`0 MiB` RAM impact) while purging `/tmp/sc-target` immediately after every single-crate compile, and keep chaining consecutive Slot `[1]` workloads (including unsealed monolith decomposition below `1,800` lines, `400`-line room patrols, and `verify-crates-budgeted` Merkle-pinned single-crate Cargo `fmt`/`clippy`/`test` sweeps) inside the same turn whenever `craft-rig status` prints `MARATHON PACING : AUTO_CHAIN_CONTINUE` (`< 55m` elapsed and `MemAvailable >= 1500 MiB`), yielding only on `YIELD_CLEAN_CHECKPOINT` (`>= 55m`), `YIELD_LOW_RAM_SAFETY`, or true `YIELD_CONVERGED_GREEN`.
