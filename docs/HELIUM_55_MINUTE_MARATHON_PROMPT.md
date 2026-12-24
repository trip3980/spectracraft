# SpectraCraft — Gemini Helium Multi-Hour 122-File Full-Territory Adversarial Depletion Runbook

**Target Model**: **Gemini Helium** (`Thinking: xhigh`, `1M` output tokens)\
**Target Repository**: `https://github.com/trip3980/spectracraft` (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`)\
**Dispatch Board & Referee**: [`docs/FLEET_BATON.json`](./FLEET_BATON.json) · [`scripts/fleet-relay.mjs`](../scripts/fleet-relay.mjs)\
**Ledger**: [`docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`](./research/HELIUM_LANE2_204_STRESS_LEDGER.md)

---

## Section 1 — Mission & Relay Contract

When `node scripts/fleet-relay.mjs status --expect-model helium` confirms **Gemini Helium** owns the active baton (`0` unmapped `.rs` files, `0` open `open_carbon_bug_cards`, `0` open `open_neon_structural_splits`, `consecutive_zero_bug_full_sweeps < 3`), your job is **100%-Territory Adversarial Defect Depletion**:

1. **Zero Production `.rs` Edits**: Never modify production modules under `crates/**/src/**`, `spectracraft-mono/src/**`, `apps/**/src/**`, `src-tauri/src/**`, or `research/spectracraft-causal-lab/src/**`. Only author or extend compiled `#![forbid(unsafe_code)]` adversarial test suites (`research/spectracraft-causal-lab/tests/*.rs` or workspace integration tests without touching locked ratchet/seal files), `docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`, and `docs/FLEET_BATON.json`.
2. **Pull Unprobed Modules Deterministically**: Read `docs/FLEET_BATON.json -> territory_map` and filter every entry where `role == "production_module"` and `probed_in_active_sweep == false`. Work wave by wave across **all `122` files** (`crates/*`, `spectracraft-mono`, `apps/spectracraft-gpui` static/headless logic, `src-tauri`, and `research/spectracraft-causal-lab`), covering modules beyond Track B that have never been adversarially stressed.
3. **Adversarial Probe Matrix Per Module**:
   * Sample rates `8_000..=384_000 Hz` (`8_000`, `11_025`, `16_000`, `22_050`, `32_000`, `44_100`, `47_999`, `48_000`, `88_200`, `96_000`, `176_400`, `192_000`, `384_000`),
   * Micro-buffers & remainder edges (`0`, `1`, `2`, `3`, `15`, `16`, `17`, `31`, `32`, `33`, `511`),
   * `NaN`, `±Inf`, denormal tails (`10,000+`-sample decay check: zero subnormals `|x| > 0 && |x| < 1e-300`),
   * Four-distribution metamorphic traps (`D1 = 1.0x`, `D2 = 3.0x` crest, `D3 = 0.01x` whisper, `D4 = -1.0x` odd-symmetry / polarity flip),
   * Seeded DST interleavings (`app_session` Undo/Redo, pin mutations, worker cancellation, `.scproj` save/reload roundtrips),
   * Binary & file-format fuzzing (`SCV2` headers/varints/CRC/payload NaNs, `.scproj` malformed JSON/marquee bounds, DAW interchange edge cases),
   * Full `CATALOG_204` Rosetta v2 & `MirrorReceiptV2` perceptual sanity gates (`scvec_v2_engine`, `real_recording_acoustic_guard_and_healer`).
4. **Warm Multi-Core Native Build Harness**:
   ```bash
   set -euo pipefail
   CARGO_BUILD_JOBS=$(nproc) cargo test --manifest-path research/spectracraft-causal-lab/Cargo.toml --test <TEST_TARGET> -- --nocapture
   CARGO_BUILD_JOBS=$(nproc) cargo test --locked -p <WORKSPACE_CRATE> --test <TEST_TARGET>
   node scripts/verify-source-manifest.mjs
   node scripts/verify-research-docs.mjs
   node scripts/verify-gpui-and-mirror-hygiene.mjs
   ```
   Retain warm incremental `target/` caches between waves during an active multi-hour shift; remove `research/spectracraft-causal-lab/target` and `$HOME/.bun/install/cache` before final handoff if temporary build artifacts are not needed.
5. **Pure Safe Rust in Tests**: Every test file you author starts with `// SPDX-License-Identifier: LicenseRef-MITNC-1.0` and `#![forbid(unsafe_code)]`, and contains zero literal `.unwrap(` or `.expect(` substrings (return `Result<(), String>` or use explicit `assert!` / `matches!` guards).

---

## Section 2 — Wave Persistence & Hard Stop Rules

After completing each wave of unprobed production modules:

1. Record measured reproducers or clean-sweep results in [`docs/research/HELIUM_LANE2_204_STRESS_LEDGER.md`](./research/HELIUM_LANE2_204_STRESS_LEDGER.md).
2. Persist `docs/FLEET_BATON.json` via `/fs/write`:
   * Set `probed_in_active_sweep = true` and increment `total_adversarial_probes` on each probed module in `territory_map`.
   * For every genuine bug, panic, `NaN`/`Inf` leak, parity failure, or contract breach found, append a structured card (`status: "open"`, exact file paths, severity, minimal reproducer summary) to `open_carbon_bug_cards` and replace failing production assertions with non-panicking diagnostic bug trackers so test suites continue compiling.
3. **Hard Stop Condition (When 100% of `production_module` entries in `territory_map` have `probed_in_active_sweep == true`)**:
   * **Case A (`bugs_found >= 1` in active sweep)**:
     * Set `depletion_scoreboard.consecutive_zero_bug_full_sweeps = 0`.
     * Append sweep summary to `depletion_scoreboard.sweep_history` and reset `probed_in_active_sweep = false` on all `territory_map` entries for the next full sweep.
     * Persist `docs/FLEET_BATON.json` via `write_to_file`, run `node scripts/fleet-relay.mjs status`, stop immediately, and output:
       `SHIFT COMPLETE — HAND OFF TO GEMINI CARBON`
   * **Case B (`bugs_found == 0` across 100% of production modules)**:
     * Increment `depletion_scoreboard.consecutive_zero_bug_full_sweeps` (`+1`) and `depletion_scoreboard.current_sweep_number` (`+1`).
     * Append clean-sweep record to `depletion_scoreboard.sweep_history`; if `consecutive_zero_bug_full_sweeps < 3`, reset `probed_in_active_sweep = false` for the next consecutive sweep.
     * Persist `docs/FLEET_BATON.json` via `write_to_file` and run `node scripts/fleet-relay.mjs status`:
       * If `consecutive_zero_bug_full_sweeps < 3`, continue immediately to the next full sweep (or hand off per `fleet-relay.mjs`).
       * If `consecutive_zero_bug_full_sweeps >= 3` and breakthrough plateau rounds remain (`< 3`), stop and output **`SHIFT COMPLETE — HAND OFF TO GEMINI CARBON`**.
       * If `fleet-relay.mjs status` prints `PROJECT ENDPOINT REACHED`, halt immediately and print **`PROJECT ENDPOINT REACHED — HALT ALL MODELS FOR ROBERT'S EARS`**.
