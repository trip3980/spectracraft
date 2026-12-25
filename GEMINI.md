# SpectraCraft — Agent Entry Pointer

Read these five authoritative files and run `node scripts/fleet-relay.mjs recover-after-drop && node scripts/fleet-relay.mjs status` first:

1. **System Rules, `4 GB` Anti-Drop Law & Clean-Sweep Ladder (`Hydrogen -> Helium -> Neon -> Carbon`)**: [`.agents/AGENTS.md`](./.agents/AGENTS.md)
2. **Drop-Proof 400-Line Patrol Baton & Checkpoints (`v4.1`)**: [`docs/FLEET_BATON.json`](./docs/FLEET_BATON.json) (`docs/patrol_checkpoints/`, `scripts/fleet-relay.mjs`)
3. **SHA-256 Audit Ratchet, Verification Ledger & Workspace Map**: [`STATE.json`](./STATE.json) · [`docs/CARBON_WORKSPACE_MAP.md`](./docs/CARBON_WORKSPACE_MAP.md)
4. **Canonical Physics & White Paper (`Laws 1–49`, DOI `10.5281/zenodo.25549024`)**: [`docs/MATH_SPEC.md`](./docs/MATH_SPEC.md) · [`WHITEPAPER.md`](./WHITEPAPER.md)

100% PURE NATIVE RUST POLICY: Zero Python (.py or .ipynb) scripts, wrappers, or python3 CI commands anywhere in this repository; all physics proofs, corpus audits, CLI subcommands, and public examples must be written in compiled Rust under MITNC-1.0. Open-foundation `crates/vc-codec` carries `SPDX-License-Identifier: MIT OR Apache-2.0` (`0` `MITNC-1.0` deps; `#![forbid(unsafe_code)]`).
ZERO-FILE-LOSS `4 GB` RULE: Persist every edit via `write_to_file` / `replace_file_content` BEFORE compiling; run single-crate `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/sc-target` with same-call `rm -rf /tmp/sc-target` (skip `cargo` on `spectracraft-gpui` when `MemTotal < 12000 MiB`).
