# VectraCraft — Post-Volume-IV Four-Rung Clean-Sweep & `4 GB` Anti-Drop Protocol (`v4.1`)

**Target Repository**: `https://github.com/trip3980/vectracraft-vx` (Studio/QA/Workstation/Research crates: `SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0`; Open-Foundation `crates/vx-codec`: `SPDX-License-Identifier: MIT OR Apache-2.0` with `0` `VCSAL-1.0` dependencies)  
**Dispatch Board**: [`docs/FLEET_BATON.json`](./FLEET_BATON.json) (`schema_version: 4`) · **Sharded Host-VFS Checkpoints**: `docs/patrol_checkpoints/` · **Referee**: [`scripts/fleet-relay.mjs`](../scripts/fleet-relay.mjs) (`v4.1`)  
**Policy Spine**: [`.agents/AGENTS.md`](../.agents/AGENTS.md) (Rules 1–13) · [`GEMINI.md`](../GEMINI.md) · [`STATE.json`](../STATE.json)

---

## Nine-Member Workspace Scope (`Laws 1–49`)

1. **`crates/vx-codec`** (`MIT OR Apache-2.0`, `#![forbid(unsafe_code)]`, `0` `VCSAL-1.0` dependencies): Open-foundation `VCS1`/`.vxpack` codec, 5-container carrier, 4-format sampler bridge, zero-copy wave-image archive mount (`RFC 1951` DEFLATE), dual-real arena frame, bounded LRU wave-image cache, and Steffen tick splines (`Laws 35–40`, `Laws 45–47`).
2. **`crates/vx-core`** (`LicenseRef-VectraCraft-Source-Available-1.0`): Core error contracts, rate validation (`8 kHz..=384 kHz`), and attack guards.
3. **`crates/vx-qa`** (`LicenseRef-VectraCraft-Source-Available-1.0`): Extracted QA diagnostics, spectral/repeatability metrics, baseline repeatability contracts, vector sonority auditing, and source qualification kernels.
4. **`crates/vx-instruments`** (`LicenseRef-VectraCraft-Source-Available-1.0`): `CATALOG_204` physical-instrument book priors, `RosettaAcousticContract`, Mode B HDR solidification (`Laws 25–30`), and 972-microphone 3D room capture (`studio_catalog.rs`, `studio_pipeline.rs`).
5. **`crates/vx-reperform`** (`LicenseRef-VectraCraft-Source-Available-1.0`): WAV-free `.scvec v2` `56,448,000 Hz` engine, `RosettaInstrumentPrior` & `RSB1` 204-instrument swatch bank, `PerceptualAcousticSanityAuditor`, FSST2 + Wasserstein healer, sub-Haas `23.2 ms` four-layer triangulation, soft-track re-recorder (`Take 1 = Raw / Take 2 = Re-Recorded`, `Law 48`), and equal-depth canvas (`Law 49`).
6. **`vectracraft-mono`** (`LicenseRef-VectraCraft-Source-Available-1.0`): Production workstation session spine, `64`-step COW Undo/Redo, atomic `.scproj` persistence, DAW interchange/C99 FFI plugin host, and `vectracraft-cli` / `vectracraft-qa` binaries (`61`-entry `SOURCE-SHA256.json`).
7. **`apps/vectracraft-gpui`** (`LicenseRef-VectraCraft-Source-Available-1.0`, `[workspace] exclude`): Sole native Zed GPUI 3-pane ArtCraft desktop workstation (`workstation_panels.rs`, `audio_canvas.rs`, `inspector.rs`, `transport.rs`, `help_about.rs`).
8. **`src-tauri`** (`LicenseRef-VectraCraft-Source-Available-1.0`, `[workspace] exclude`): Cross-platform Tauri IPC bridge.
9. **`research/vectracraft-causal-lab`** (`LicenseRef-VectraCraft-Source-Available-1.0`, `[workspace] exclude`): Track-B zero-dependency proving ground for `Laws 8–49` and the 5-Stage `EVOLVE-BLOCK` Cascade Evaluator.

---

## Four-Rung Clean-Sweep Ladder (`Hydrogen -> Helium -> Neon -> Carbon`)

Every shift begins with `node scripts/fleet-relay.mjs recover-after-drop && node scripts/fleet-relay.mjs status` so `v4.1` replays all host-persisted `docs/patrol_checkpoints/*.json` files automatically:

| Rung | Active Model Role | Core Assignment & `4 GB` Anti-Drop Discipline | Exit Gate & Handoff Banner |
| :--- | :--- | :--- | :--- |
| **1** | **Gemini Hydrogen** (`gemini-4-hydrogen`, `Thinking: xhigh`) | Read-only all-lines patrol (`< 80 MB` RAM, `0` `/tmp/rustup` or Cargo runs, `0` `.rs` edits). Locks `<= 4` `400`-line blocks via `issue-ticket`, reads every line via `view_file`, writes verified anchors + unique `>= 40`-char line-cited notes + concrete `>= 12`-char `breaking_input` findings directly to `docs/patrol_checkpoints/ticket_NNNN.json` via `write_to_file`, and runs `checkin`. | Patrols continuously until `unpatrolledBlocks == 0`, consolidates `docs/FLEET_BATON.json` via `write_to_file`, and prints `SHIFT COMPLETE — HAND OFF TO GEMINI HELIUM` (or next active queue holder). |
| **2** | **Gemini Helium** (`gemini-helium`, `Thinking: xhigh`) | Eliminates `100%` of `TIER_1_PEON` cards directly in `.rs` files. Persists every edit via `replace_file_content` or `write_to_file` BEFORE compiling; tests one crate at a time (`< 45s`, `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/sc-target` + same-call `rm -rf /tmp/sc-target`); persists `docs/patrol_checkpoints/fix_<CARD_ID>.json` and refreshed `SOURCE-SHA256.json` via `write_to_file`. | Clears all active Tier-1 cards (`0` remaining) and prints `SHIFT COMPLETE — HAND OFF TO GEMINI NEON` (or next active queue holder). |
| **3** | **Gemini Neon** (`gemini-4-neon`, `Thinking: xhigh`) | Resolves `100%` of `TIER_2_STRUCTURAL` cards (GPUI seams, lockfiles, `deny.toml`, Track-A/Track-B twin alignment, and `STATE.json` ratchet hashes). Persists edits via `replace_file_content` or `write_to_file` BEFORE checks; enforces the `MemTotal >= 12000` MiB guard around `apps/vectracraft-gpui` (`verify-ui-wiring.mjs` + `verify-gpui-and-mirror-hygiene.mjs` on `4 GB` sandboxes); purges `/tmp/sc-target` in the same shell call. | Clears all active Tier-2 cards and `STATE.json` ratchet mismatches and prints `SHIFT COMPLETE — HAND OFF TO GEMINI CARBON`. |
| **4–6** | **Gemini Carbon** (`gemini-4-carbon`, `Thinking: High`) | Solves `TIER_3_KINGPIN` `Laws 1–49` physics cards with host-persisted edits BEFORE low-RAM single-crate tests, coordinates post-fix block verification (Rung 5A), passes all `verify-*.mjs` and single-crate green checks (Rung 5B), runs `mark-clean-baseline-verified`, and persists `docs/FLEET_BATON.json` via `write_to_file`. | Prints **`CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT`** for human listening sign-off (`v18_human_listening`). |

---

## Mandatory `4 GB` Container-Drop Guardrails (All Rungs)

1. **Host-VFS Persistence Before Compile**: Never rely on `fs.writeFileSync` or shell redirects alone; commit every durable file through `write_to_file`, `replace_file_content`, or `delete_file` prior to invoking `cargo`.
2. **Same-Call `/tmp/sc-target` Purge (Stages 2–4)**: Append `; STATUS=$?; rm -rf /tmp/sc-target /tmp/rustup/cargo/registry/cache/*; free -m; exit $STATUS` to every single-crate `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0` Cargo command.
3. **`MemTotal >= 12000` MiB Desktop Link Guard**: Skip `cargo` on `apps/vectracraft-gpui` whenever container `MemTotal < 12000` MiB, running `node scripts/verify-ui-wiring.mjs && node scripts/verify-gpui-and-mirror-hygiene.mjs` instead.
4. **Fast `< 50 MB` RAM Static Preflight**:
   ```bash
   set -euo pipefail
   node scripts/fleet-relay.mjs recover-after-drop
   node scripts/fleet-relay.mjs status
   node scripts/verify-ui-wiring.mjs
   node scripts/verify-source-manifest.mjs
   node scripts/verify-research-docs.mjs
   node scripts/verify-gpui-and-mirror-hygiene.mjs
   ```
