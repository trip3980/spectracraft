# VectraCraft VX — Gemini Carbon Handoff Brief (`VX-Stage` & Unified Workstation)

> **Primary Staged Execution Specifications**:
> - **Standalone `VectraCraft VX Player` (`crates/vx-stage-player` — AUTHORITATIVE for Player UI, Solid Theme & Multi-Format Codecs)**: [`docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`](./VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md) + [`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`](./VX_PLAYER_STANDALONE_MASTER_PROMPT.md) (`6,222` lines — `6,071`-line zero-dependency `#![forbid(unsafe_code)]` Rust baseline, VLC-faithful 6-menu cascading bar, zero-blur `WarmClusterSolidTheme`, clean idle startup, and pure-Rust `WAV`/`MP3`/`FLAC`/`OGG`/`AIFF`/`BWF`/`.vxs` export & import).
> - **Unified `VX-Stage` Workstation Spine & Sync (`crates/vx-workstation-spine`, `crates/vx-stage-sync`)**: [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md) (`7,726` lines — verbatim math proofs, verified dependency ledger, non-destructive vector switchover, `705.6 MHz` sync engine, and 6-platform packaging blueprint).

---

## 1. Live Repository Baseline (Pre-Carbon Clean Green State)

This staging pass intentionally left **zero** `.rs` source edits, **zero** `Cargo.toml`/`Cargo.lock` edits, and **zero** `src-tauri/` or `apps/vectracraft-gpui/` edits so **Gemini Carbon** starts from a `100%` verified green workspace:

- **CraftRig Seal**: `CRAFT_RIG_CONVERGED_GREEN` (`seal=51587558ae82c7782a89b88b`, tier `SANDBOX_HEADLESS_AND_CONTRACT_SEAL`, `craft-rig/VERIFICATION_GATE_RECEIPT.json`, `609 / 609` `400`-line rooms patrolled).
- **Hardened Crates (`9/9`, NOT `4/9`)**: Both master prompts were drafted at an earlier snapshot (`61fb030`, `4` hardened crates). In the live workspace today, **all `9/9` target crates** in `craft-rig/CRATE_HARDENING_LEDGER.json` are already hardened and sealed:
  1. `crates/vx-qa`
  2. `crates/vx-reperform`
  3. `crates/vx-codec`
  4. `crates/vx-core`
  5. `crates/vx-instruments`
  6. `vectracraft-mono`
  7. `apps/vectracraft-gpui`
  8. `src-tauri`
  9. `research/vectracraft-causal-lab`
- **Recent Shopkeeper Ceilings**: `crates/vx-qa/src/source_qualification/scorer.rs` (`1461L`, ceiling `1468L`, leaf spoke `scorer_contour.rs`), `apps/vectracraft-gpui/src/audio_canvas.rs` (`1418L`, ceiling `1440L`), and `src-tauri/src/lib.rs` (`1420L`, ceiling `1440L`) were already peeled and sealed. Do not revert any prior hardening work, `craft-rig/` v0.8.0 modules, or `.github/workflows/desktop-ci.yml`.
- **Governance Gates**: All four `node scripts/verify-*.mjs` scripts, `node scripts/fleet-relay.mjs status`, and `craft-rig audit-discipline` pass cleanly on this baseline.

---

## 2. Critical CraftRig Guardrails Before Writing Code (Traps Already Identified)

1. **`craft-rig.json` `1800`-Line Hard Ceiling (`crates/vx-stage-player`)**:
   - In `docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`:
     - `crates/vx-workstation-spine/src/lib.rs` is `~1,130` lines (under `soft_warn_lines: 1200` and `hard_ceiling_lines: 1800`).
     - `crates/vx-stage-sync/src/lib.rs` is `~1,210` lines (under `hard_ceiling_lines: 1800`; optionally peel `tests.rs` so `lib.rs` stays under `1200L`).
   - In the **authoritative standalone player spec** (`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`, `6,071` lines of Rust):
     - **Section 8 alone spans `~2,211` lines (`L2456..4666`)**, which exceeds `hard_ceiling_lines: 1800` if emitted into one `emblem_and_ui.rs` file!
   - **Required Action for Carbon**: Materialize `crates/vx-stage-player` using the `8`-spoke modular split detailed in [`docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`](./VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md) (`lib.rs`, `vxs_engine.rs`, `sync_and_ltc.rs`, `emblem_and_theme.rs`, `menus_and_modals.rs`, `native_ui.rs`, `turnkey_and_bwf.rs`, `multiformat_io.rs`, plus `tests/player_verification.rs`) with flat `pub use` re-exports in `src/lib.rs` so every `.rs` file stays `< 1,150` lines while preserving 100% identical public APIs and passing tests.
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
4. **Step 3 — Materialize `crates/vx-stage-player` (Authoritative Standalone Player, `8` Spokes `< 1,150L` Each)**:
   - Follow [`docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`](./VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md) and [`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`](./VX_PLAYER_STANDALONE_MASTER_PROMPT.md) (superseding the earlier Liquid-Glass HTML player concept) to create `Cargo.toml` (`[dependencies]` empty) + `8` modular `src/*.rs` spokes + `tests/player_verification.rs` implementing the two-tile `.vxs` container, `70 Hz` `LR4` dual-regime bass router, `AES67` `L24` RTP sender, `705.6 MHz` sync/LTC, zero-blur `WarmClusterSolidTheme` (`uses_backdrop_blur = false`), VLC-faithful 6-menu cascading top bar, clean idle `192 x 192` transparent golden emblem startup, pure-Rust `WAV`/`MP3`/`FLAC`/`OGG`/`AIFF`/`BWF`/`.vxs` export & import, Clickwrap EULA gate, and Phase-1 desktop / Phase-2 mobile turn-key manifests.
   - Verify with `cargo clippy -p vx-stage-player --all-targets -- -D warnings && cargo test -p vx-stage-player` (`7/7` baseline tests, plus Stage-2 Deep Hardening upgrades listed in Section 5 of `docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`).
5. **Step 4 — Studio/Player Shell Binding, `craft-ipc` Sync & 6-Platform Assets**:
   - Wire `NativeVxPlayerApp::render_native_ui` into `apps/vectracraft-gpui`, expose `export_standalone_player_from_desktop_app` in `src-tauri` without breaking existing `src-tauri` IPC contracts, connect live `craft-ipc` Flicks cursor sync, and attach `cpal` real-time output driving `step_audio_block`.
6. **Step 5 — Patrol, Reseal, Verify & Scoreboard Sync**:
   - Confirm all unit and integration tests pass with `0` warnings across the new crates.
   - Run `craft-rig fmt-workspace`, patrol all new `400`-line rooms, run `craft-rig reseal-hashes --mono-dir vectracraft-mono`, run all four `node scripts/verify-*.mjs` gates plus `craft-rig audit-discipline`, run `craft-rig verify-green` (re-invoking once if `CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED` exits `0` at `210s`), record newly hardened crates in `craft-rig/CRATE_HARDENING_LEDGER.json`, refresh `craft-rig sync-scoreboard`, and preserve the `v18_human_listening` protected human ear gate.
