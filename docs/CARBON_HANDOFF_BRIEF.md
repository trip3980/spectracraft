# VectraCraft VX — Gemini Carbon Handoff Brief (`VX-Stage` & Unified Workstation)

> **Primary Staged Execution Specification**: [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md) (`7,726` lines — complete verbatim math proofs, verified dependency ledger, 3 pure-Rust crates, embedded `192 x 192` transparent `VECTRA CRAFT` emblem, responsive Liquid Glass player HTML template, and 6-platform turn-key packaging blueprint).

---

## 1. Live Repository Baseline (Pre-Carbon Clean Green State)

This staging pass intentionally left **zero** `.rs` source edits, **zero** `Cargo.toml`/`Cargo.lock` edits, and **zero** `src-tauri/` or `apps/vectracraft-gpui/` edits so **Gemini Carbon** starts from a `100%` verified green workspace:

- **CraftRig Seal**: `CRAFT_RIG_CONVERGED_GREEN` (`seal=015a5d6e37bc19789a459a8e8ed4492f9ee0c2ad094031f1006fce6d9b89b8a4`, tier `SANDBOX_HEADLESS_AND_CONTRACT_SEAL`, `craft-rig/VERIFICATION_GATE_RECEIPT.json`).
- **Hardened Crates (`9/9`, NOT `4/9`)**: The master prompt was drafted at an earlier snapshot (`61fb030`, `4` hardened crates). In the live workspace today, **all `9/9` target crates** in `craft-rig/CRATE_HARDENING_LEDGER.json` are already hardened and sealed:
  1. `crates/vc-qa`
  2. `crates/vc-reperform`
  3. `crates/vc-codec`
  4. `crates/vc-core`
  5. `crates/vc-instruments`
  6. `vectracraft-mono`
  7. `apps/vectracraft-gpui`
  8. `src-tauri`
  9. `research/vectracraft-causal-lab`
- **Recent Shopkeeper Ceilings**: `apps/vectracraft-gpui/src/audio_canvas.rs` (`1418L`, ceiling `1440L`) and `src-tauri/src/lib.rs` (`1420L`, ceiling `1440L`) were already peeled and sealed. Do not revert any prior hardening work, `craft-rig/` v0.8.0 modules, or `.github/workflows/desktop-ci.yml`.
- **Governance Gates**: All four `node scripts/verify-*.mjs` scripts, `node scripts/fleet-relay.mjs status`, and `craft-rig audit-discipline` pass cleanly on this baseline.

---

## 2. Critical CraftRig Guardrails Before Writing Code (Traps Already Identified)

1. **`craft-rig.json` `1800`-Line Hard Ceiling (`crates/vx-stage-player`)**:
   - In `docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`:
     - `crates/vx-workstation-spine/src/lib.rs` is `~1,130` lines (under `soft_warn_lines: 1200` and `hard_ceiling_lines: 1800`).
     - `crates/vx-stage-sync/src/lib.rs` is `~1,210` lines (under `hard_ceiling_lines: 1800`; optionally peel `tests.rs` so `lib.rs` stays under `1200L`).
     - **`crates/vx-stage-player/src/lib.rs` is `~3,040` lines** — writing all `3,040` lines into one `src/lib.rs` file will fail `craft-rig`'s `hard_ceiling_lines: 1800` check!
   - **Required Action for Carbon**: Split `crates/vx-stage-player/src/` into cohesive submodules (for example `src/lib.rs`, `src/vxs_container.rs`, `src/bwf_rf64_exporter.rs`, `src/aes67_rtp.rs`, `src/emblem_and_theme.rs`, `src/turnkey_manifests.rs`, and `src/tests.rs`) with `pub use` re-exports in `src/lib.rs` so every `.rs` file stays `< 1,000` lines while preserving 100% identical public APIs and all `11` unit tests.
2. **Zero-Unsafe & Zero-Panic Policy**:
   - Every new crate and submodule must carry `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` in both production and `#[cfg(test)]` modules (every test returns `Result<(), ErrorType>`).
3. **Zero Legacy Brand Strings & `GEMINI.md` 12-Line Limit**:
   - `scripts/verify-research-docs.mjs` scans every text file in the repository for pre-rebrand repository URLs and enforces `GEMINI.md <= 12` lines. Always use `https://github.com/trip3980/vectracraft-vx` and leave `GEMINI.md` untouched.
4. **Explicit Noun Clarity (`CraftRig` `discipline_compiler` Rule)**:
   - Maintain zero standalone neuter singular pronouns across all new Rust code, comments, docstrings, HTML labels, JSON manifests, and commit notes; name explicit nouns everywhere.
5. **Permissive-Only Licenses & `4 GB` RAM Container Discipline**:
   - Zero `GPL`/`LGPL`/`AGPL`/`MPL-2.0`/`CC BY-NC-SA`/`AAX`/`ASIO` crates.
   - Persist `<= 3–4` files per bite, compile with `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/sc-target`, and delete `/tmp/sc-target` in the same shell call so RAM stays `< 2.2 GiB`.
   - Rust toolchain path inside this container: `export RUSTUP_HOME=/tmp/rustup/rustup CARGO_HOME=/tmp/rustup/cargo PATH="/tmp/rustup/cargo/bin:$PATH"`.

---

## 3. Ordered Execution Sequence for Gemini Carbon

Follow Steps `0` through `5` of [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md) across clean RAM-safe bites:

1. **Step 0 — Session Start & Workspace Registration**:
   - Run `cargo run --quiet --manifest-path craft-rig/Cargo.toml -- session-start` and `status`.
   - Register `"crates/vx-workstation-spine"`, `"crates/vx-stage-sync"`, and `"crates/vx-stage-player"` in root `Cargo.toml` `[workspace] members` (and add those three crates to `craft-rig.json` `hardening_target_crates` once ready for hardening).
2. **Step 1 — Materialize `crates/vx-workstation-spine`**:
   - Create `Cargo.toml` + `src/lib.rs` (non-destructive vaulted WAV vs `~1 MB` vector switchover, 3-level semantic zoom, causal monotone cubic Bézier solver, 19-mode slow-motion energy law, dual `Hz` + `Note + cents` inspector, vibrato-preserving Pitch Center Snap, `20 ms` heterodyne splice, Smart-WAV `RIFF`/`RF64`/`VXD1` + 3-tier landmark relinker, downstream pixel-plugin cache DAG, and `encoderCraft` IPC builder).
   - Verify with `cargo clippy -p vx-workstation-spine --all-targets -- -D warnings && cargo test -p vx-workstation-spine` (`6/6` tests).
3. **Step 2 — Materialize `crates/vx-stage-sync`**:
   - Create `Cargo.toml` + `src/lib.rs` (and optional `src/tests.rs` to stay `< 1200L`) implementing the `705.6 MHz` flicks clock, `SMPTE ST 12-1 / PAL / ST 12-3` bi-phase Manchester LTC codec, `120 Hz` / `240 Hz` QMS-VRR pulldown separation, and zero-warble critically damped PI PLL.
   - Verify with `cargo clippy -p vx-stage-sync --all-targets -- -D warnings && cargo test -p vx-stage-sync` (`7/7` tests).
4. **Step 3 — Materialize `crates/vx-stage-player` (Modularized `< 1,000L` per file)**:
   - Create `Cargo.toml` + modular `src/*.rs` files implementing the `.vxs` theatrical container (`10s` seekable tiles, `16` languages, `Stereo 2.0 / VX 2.1 / VX 5.1 / VX 7.1.4 / VX 12.0`), `70 Hz` `LR4` dual-regime bass router, Day-1 `24-bit` streaming BWF/`RF64` exporter, standard-library `AES67` `L24` RTP sender, WCAG-verified `WarmBrassLiquidGlassTheme`, embedded `192 x 192` transparent `VECTRA CRAFT` emblem (`backing_circle: false`, `bevel_ring: false`), and 6-OS Tauri v2 turn-key manifest generator.
   - Verify with `cargo clippy -p vx-stage-player --all-targets -- -D warnings && cargo test -p vx-stage-player` (`11/11` tests).
5. **Step 4 — Responsive Liquid Glass Player Template & 6-Platform Assets**:
   - Write `apps/vx-stage-desktop/vx_stage_desktop_player.template.html` from Section `4.1` of `docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md` and materialize any 6-platform Tauri v2 file-association assets without breaking existing `src-tauri` IPC contracts.
6. **Step 5 — Patrol, Reseal, Verify & Scoreboard Sync**:
   - Confirm `24/24` unit tests pass with `0` warnings across the three new crates.
   - Run `craft-rig fmt-workspace`, patrol all new `400`-line rooms, run `craft-rig reseal-hashes --mono-dir vectracraft-mono`, run all four `node scripts/verify-*.mjs` gates, run `craft-rig verify-green` (re-invoking once if `CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED` exits `0` at `210s`), refresh `craft-rig sync-scoreboard`, and preserve the `v18_human_listening` protected human ear gate.
