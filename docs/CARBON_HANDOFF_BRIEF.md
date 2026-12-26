# SpectraCraft — Gemini Carbon Handoff Brief

- **Campaign Epoch**: `POST_V4_LAWS_1_TO_49_CLEAN_SWEEP_V42_RESCAN_20261226`
- **Patrol Coverage**: `537/537` `400`-line blocks across `156` `.rs` files (`182,269` lines; `unpatrolledBlocks == 0`)
- **Governance & Ratchet Gates**: All four verification scripts (`verify-research-docs.mjs`, `verify-ui-wiring.mjs`, `verify-gpui-and-mirror-hygiene.mjs`, `verify-source-manifest.mjs`) pass with `Ratchet Mismatches == 0` (`35` `STATE.json -> v1_audit_ratchet` sealed files untouched) and `0` Python files.

---

## 1. `TIER_1_PEON` Cards Patched & Host-VFS Checkpointed by Hydrogen (`8` Cards)

Every unsealed `TIER_1_PEON` finding was repaired in Rust source, Track-B mirrored where applicable, manifest-hashed (`spectracraft-mono/SOURCE-SHA256.json`), and recorded under `docs/patrol_checkpoints/fix_<CARD_ID>.json` with `"status": "patched_awaiting_cargo_test"` because `/app/applet/Cargo.lock` awaits Carbon lockfile synchronization for `storytold/craft-libs` (`rev = "4557d965013a5472dd75436a9748c15bbd4c4444"`):

1. `V4-T1_PEON-METRICS-L9` (`crates/sc-qa/src/metrics.rs:9`): Added `x.len() < 2` input guard in `welch` to prevent zero Hann window sum and `NaN` power bins on single-sample slices.
2. `V4-T1_PEON-ROSETTA_SWATCHES-L465` (`crates/sc-reperform/src/rosetta_swatches.rs:458..463` + Track-B twin `research/spectracraft-causal-lab/src/rosetta_swatches.rs`): Clamped `min_lag` and `max_lag` strictly below `win` in `blind_discover_f0_hz` so high sample rates on short slices cannot underflow `win - lag`.
3. `V4-T1_PEON-ROSETTA_SWATCHES-L983` (`crates/sc-reperform/src/rosetta_swatches.rs:980..989` + Track-B twin `research/spectracraft-causal-lab/src/rosetta_swatches.rs`): Replaced uncapped buffer sizing in `Vcs1VectorClip::synthesize_wave` with `needed_len = n_orig.saturating_add(pad.saturating_mul(2))` and early loop termination once `s >= needed_len`.
4. `V4-T1_PEON-SAMPLER_BRIDGE-L758` (`crates/vc-codec/src/sampler_bridge.rs:756..760`): Clamped `n_pts` in `extract_riff_wav_cue_slices` via `.min((csz - 4) / 24)` so malformed `dwCuePoints` headers cannot stall CPU loops.
5. `V4-T1_PEON-CAPTURE-L312` (`spectracraft-mono/src/capture.rs:312..339`): Rejected `rate > 384_000` in `render_length`, capped `ir_len` at 30 seconds, switched length arithmetic to `saturating_add`/`saturating_sub`, and added `i + 1 < b.len()` guard (`SOURCE-SHA256.json` refreshed).
6. `V4-T1_PEON-VOICE_MODEL-L1321` (`spectracraft-mono/src/voice_model.rs:1315..1325`): Enforced `c.is_finite()` / `!shift_c.is_finite()` before clamping contextual cent shifts in `derive_voice_track_for_render_with_context` (`SOURCE-SHA256.json` refreshed).
7. `V4-T1_PEON-VOICE_MODEL-L1537` (`spectracraft-mono/src/voice_model.rs:1540..1546`): Added `!directive.strength.is_finite() || !directive.start_s.is_finite() || !directive.end_s.is_finite()` guard in `apply_voice_region_directive` (`SOURCE-SHA256.json` refreshed).
8. `V4-T1_PEON-LIB-L2300` (`src-tauri/src/lib.rs:2298..2300`): Capped `start_frame` at `samples.len()` and guarded `end_frame` via `start_frame.saturating_add(gap_frames).min(samples.len())` in `repair_gap`.

---

## 2. Full White-Paper Repository Ingestion & Parity Verification

* Standalone monograph installed at `docs/POLYPHONIC_FULL_SONG_AND_HYBRID_DUAL_CODEC_WHITEPAPER.md` and linked in `docs/index.md`.
* Unified `WHITEPAPER.md` and byte-identical mirror `docs/WHITEPAPER.md` updated with **Section `10.6`**, **Falsifications `22–23`** (`## 11` heading updated to `Twenty-Three`), **Studies `19–21`** (`## 12` heading updated to `Studies 1–21`), and **References `59–60`**, preserving `"10.5281/zenodo.25549024"` and `"Laws 1–30"` invariants.
* Verified SHA-256 parity (`WHITEPAPER.md` == `docs/WHITEPAPER.md`: `757762ec1104af21047f5ba20dc655930c9a6a9d5644a5d9c67152e1ab07f61c`) and clean exit (`0`) across `verify-research-docs.mjs`, `verify-ui-wiring.mjs`, `verify-gpui-and-mirror-hygiene.mjs`, and `verify-source-manifest.mjs`.

---

## 3. Pre-Isolated Remaining Work for Gemini Carbon

1. **Workspace `Cargo.lock` Sync (`storytold/craft-libs` `rev = "4557d965013a5472dd75436a9748c15bbd4c4444"`)**:
   * Regenerate `/app/applet/Cargo.lock` (plus `apps/spectracraft-gpui/Cargo.lock` and `src-tauri/Cargo.lock` if needed) and persist lockfile diffs via `replace_file_content`.
2. **`3` Remaining Open `TIER_1_PEON` Cards Inside `STATE.json -> v1_audit_ratchet` Sealed Files (`0` `TIER_2_STRUCTURAL`, `0` `TIER_3_KINGPIN`)**:
   * `V4-T1_PEON-REAL_RECORDING_ACOUSTIC_GUARD_AND_HEALER-L774` (`crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs:774` — clamp `fft_len_pow2` to `64..=65_536` in `Fsst2ChirpletExtractor::new`).
   * `V4-T1_PEON-REAL_RECORDING_ACOUSTIC_GUARD_AND_HEALER-L992` (`crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs:992` — clamp `fft_len_pow2` to `512..=32_768` in `RealRecordingWassersteinHealer::new`).
   * `V4-T1_PEON-SCVEC_V2_ENGINE-L1518` (`crates/sc-reperform/src/scvec_v2_engine.rs:1470, 1518..1521` — replace direct `h_dbs[0]` indexing with `h_dbs.first().copied().unwrap_or(-120.0)` when `prior.overtone_ratios` is empty).
   * After fixing and Track-B syncing those two sealed modules, update their `STATE.json` ratchet hashes cleanly.
3. **Final Single-Crate Compile, Receipt Promotion, & Baseline Seal**:
   * Run low-RAM single-crate `cargo check --locked` / `cargo test --locked` across `vc-codec`, `sc-qa`, `sc-reperform`, `spectracraft-mono`, `src-tauri`, and `spectracraft-causal-lab` (with immediate `rm -rf /tmp/sc-target`, honoring the `MemTotal >= 12000` MiB guard on `apps/spectracraft-gpui`).
   * Update the `8` `docs/patrol_checkpoints/fix_<CARD_ID>.json` receipts from `"patched_awaiting_cargo_test"` to `"fixed"` alongside `3` new `fix_*.json` receipts for the sealed cards, re-patrol any newly edited ratchet blocks, verify all four `verify-*.mjs` scripts, and execute `node scripts/fleet-relay.mjs mark-clean-baseline-verified` to seal `CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT`.
