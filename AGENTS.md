# VectraCraft VX (Vector Exchange) — Vendor-Agnostic Frontier Agent Contract (`AGENTS.md`)

This repository separates **Universal Epistemic Convergence Logic** ([`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md)) from **Creator Engineering & Licensing Discipline** ([`DISCIPLINE.md`](./DISCIPLINE.md), [`LICENSE`](./LICENSE), [`LICENSE-COMMERCIAL.md`](./LICENSE-COMMERCIAL.md), and [`craft-rig.json`](./craft-rig.json)). Every model vendor (Google AI, OpenAI Codex/ChatGPT, xAI Grok, DeepSeek, local Rust agents) reads this single root contract.

## 1. Mandatory Startup & 55-Minute Multi-Phase Marathon Sequence

1. Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` once at the start of every turn.
2. Read [`DISCIPLINE.md`](./DISCIPLINE.md), [`craft-rig/DOCTRINE.md`](./craft-rig/DOCTRINE.md), [`.agents/AGENTS.md`](./.agents/AGENTS.md), and [`STATE.json`](./STATE.json).
3. Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- status` (`< 50 ms`).
4. **55-Minute Multi-Phase Marathon Auto-Chaining & Mandatory Post-Pass Recommendation (`Bite Size != Session Length`)**: Utilize the full `55`-minute session budget (`SINGLE_STAGE_SANDBOX_TARGET_SECS = 55 * 60`). Keep each individual compile/edit bite small (`<= 3–4` files persisted to disk before compiling, deleting `/tmp/*-target` in the same shell call so container RAM stays `< 2.2 GiB`), and automatically chain consecutive bites and advance into the next queued phase whenever a phase completes while `< 47` minutes have elapsed (reserving the final `~8` minutes for `craft-rig verify-green` and scoreboard seal) and `EffectiveAvail >= 1800 MiB`. At the end of every turn, seal `CRAFT_RIG_CONVERGED_GREEN`, present the `[1]..[6]` Prompt Menu, **and always highlight CraftRig's concrete `Recommended Next Stage: [Slot N]` with a 1-line live rationale**.

## 2. Local CraftRig Binding Table for VectraCraft VX

| Universal CraftRig Layer | VectraCraft VX Concrete Binding |
| :--- | :--- |
| **Desktop & SDK Brand Split** | Free interactive creator workstation: **`VectraCraft`** (`apps/vectracraft-native`) · Paid downstream corporate SDK & pipelines: **`VectraCraft VX (Vector Exchange)`** (`LICENSE-COMMERCIAL.md`, `polar.sh`, `vx_codec::vx_license_and_provenance`) |
| **Headless Spine Crates** | `crates/vx-codec`, `crates/vx-core`, `crates/vx-reperform`, `crates/vx-instruments`, `crates/vx-qa`, `crates/vx-recorder`, `crates/vx-stage-player`, `crates/vx-stage-sync`, `crates/vx-system-spine`, `crates/vx-universal-capture`, `crates/vx-universal-driver`, `crates/vx-voice-oem`, `crates/vx-workstation-spine`, `vectracraft-mono` |
| **Isolated Verification & UI Crates** | `apps/vectracraft-native` (sole Windows/Linux/macOS `egui 0.36` desktop), `research/vectracraft-causal-lab` (Track B causal lab), `craft-rig` (`MIT OR Apache-2.0` steward; Law 16 `audit-footprint` Chat-R&D gate) |
| **Canonical Governance Gates** | `node scripts/verify-research-docs.mjs`, `node scripts/verify-source-manifest.mjs`, `node scripts/verify-gpui-and-mirror-hygiene.mjs`, `node scripts/verify-ui-wiring.mjs`, `node scripts/fleet-relay.mjs status` |
| **Staged Carbon Next-Pass Spec** | [`docs/CARBON_HANDOFF_BRIEF.md`](./docs/CARBON_HANDOFF_BRIEF.md) · [`docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`](./docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md) · [`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`](./docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md) (authoritative standalone `vx-stage-player`: zero-blur solid UI, 6-menu VLC bar, pure-Rust `WAV`/`MP3`/`FLAC`/`OGG`/`AIFF`/`BWF`/`.vxs`) · [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md) (`vx-workstation-spine`, `vx-stage-sync`) |
