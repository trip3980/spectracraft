# SpectraCraft — Gemini Carbon Handoff Brief

- **Campaign Epoch**: `POST_V4_LAWS_1_TO_49_CLEAN_SWEEP_V42_RESCAN_20261226`
- **Patrol Coverage**: `543/543` `400`-line blocks across `157` `.rs` files (`184,549` lines; `unpatrolledBlocks == 0`, including `ticket_0136.json` and `ticket_0137.json`)
- **Stage 1 (Hydrogen) Status**: **COMPLETE** (`19/19` unsealed source, Cargo feature-isolation, GPUI container-selector, and documentation targets persisted + `spectracraft-mono/SOURCE-SHA256.json` updated; zero `cargo`/`rustc`/`rustup` invocations; zero Python files; `Ratchet Mismatches == 0`).

---

## 1. Completed in Stage 1 (Hydrogen)

1. **`multi-codec` Feature Isolation & `4557d965` Adapter Wiring**:
   - `Cargo.toml`, `crates/sc-instruments/Cargo.toml`, `spectracraft-mono/Cargo.toml`, and `apps/spectracraft-gpui/Cargo.toml` isolate optional `craft-audio`, `craft-media`, `craft-sf2`, `craft-sniff`, and `craft-zip` behind `multi-codec` so `plugin-ffi` (`--no-default-features --features plugin-ffi`) stays dependency-pure.
2. **Six-Container (`+ MP3 ID3v2.4`) Dual-Codec Involution & Non-Destructive Batch Shadow Mirror**:
   - `crates/vc-codec/src/containers.rs` + `crates/vc-codec/src/lib.rs`: Added `DualCodecContainerKind::Id3v24Mp3`, `encode_id3v24_synchsafe_u28` / `decode_id3v24_synchsafe_u28`, `unsynchronise_id3v24_payload` / `deunsynchronise_id3v24_payload`, `embed_vcs1_in_mp3_id3v24`, `strip_vcs1_from_mp3`, `embed_vcs1_in_riff_or_promote_bw64`, `embed_vcs1_in_flac_reusing_padding`, and `strip_vcs1_from_any_dual_codec_container`.
   - `crates/sc-instruments/src/non_destructive_batch_mirror.rs` + `crates/sc-instruments/src/lib.rs` + `spectracraft-mono/src/lib.rs`: Added `BatchOutputMode::{MirroredVectorFolder, ConsolidatedVcpackVault, AtomicHybridContainerAttach}`, `run_non_destructive_batch_mirror`, `lookup_mirrored_vector_for_source_file`, `lookup_vector_in_consolidated_vcpack_vault`, and `strip_hybrid_pockets_from_tree`.
   - `apps/spectracraft-gpui/src/workstation_panels.rs` + `apps/spectracraft-gpui/src/app.rs`: Wired `ExportContainerChoice::Id3v24Mp3` (`.mp3 (ID3v2.4 Unsync PRIV)`) and updated `"m-batch-queue"` menu label to `"Batch Queue & Shadow Mirror (Laws 31-49)..."`.
3. **Complete Unsealed GitHub Help & Docs Refresh (`Laws 1–49` + Volume V)**:
   - Updated `docs/HELP.md` (11 sections), `docs/ABOUT.md`, `README.md`, `llms.txt` / `docs/llms.txt`, `llms-full.txt` / `docs/llms-full.txt`, and `docs/MATH_SPEC.md` (Volume V Sections `V.1`–`V.4`).
4. **`TIER_1_PEON` Cards Previously Patched & Checkpointed (`8/11` Cards)**:
   - `V4-T1_PEON-METRICS-L9`, `V4-T1_PEON-ROSETTA_SWATCHES-L465`, `V4-T1_PEON-ROSETTA_SWATCHES-L983`, `V4-T1_PEON-SAMPLER_BRIDGE-L758`, `V4-T1_PEON-CAPTURE-L312`, `V4-T1_PEON-VOICE_MODEL-L1321`, `V4-T1_PEON-VOICE_MODEL-L1537`, and `V4-T1_PEON-LIB-L2300` remain in `docs/patrol_checkpoints/fix_*.json` with `"status": "patched_awaiting_cargo_test"` pending Carbon single-crate verification.

---

## 2. Stage 2 Execution Plan for Gemini Carbon (`Rungs 4–6`)

1. **Synchronize `Cargo.lock` Files (`craft-libs` `96cf105d -> 4557d965`) & Verify `plugin-ffi` Tree Gate**:
   - Run `cargo update -w` (plus `--manifest-path apps/spectracraft-gpui/Cargo.toml`, `src-tauri/Cargo.toml`, `research/spectracraft-causal-lab/Cargo.toml` if any still reference `96cf105d`) and persist every updated `Cargo.lock` via `replace_file_content`.
   - Confirm `cargo tree -p spectracraft-mono --no-default-features --features plugin-ffi | grep -E "quick-xml|zip|gpui|egui|winit"` returns zero matches.
2. **Apply `4` Sealed Edits (`seam_09` & `seam_10`) via `replace_file_content`**:
   - `apps/spectracraft-gpui/src/help_about.rs` (`seam_09`): Update Tabs 4–5 copy (`Laws 1–49` + Volume V, 6 containers, `4557d965` `craft-libs`).
   - `crates/sc-reperform/src/real_recording_acoustic_guard_and_healer.rs` (`seam_10`): Clamp `fft_len_pow2` before `.next_power_of_two()` in `Fsst2ChirpletExtractor::new` (`L774`, `64..=65_536`) and `RealRecordingWassersteinHealer::new` (`L992`, `512..=32_768`).
   - `crates/sc-reperform/src/scvec_v2_engine.rs` **and** Track-B twin `research/spectracraft-causal-lab/src/scvec_v2_engine.rs` (`seam_10`): Replace `h_dbs[0]` at lines `1470` and `1518..1521` with `h_dbs.first().copied().unwrap_or(-120.0)`.
3. **Update `STATE.json` Ratchet SHA-256 Digests & Refresh `spectracraft-mono/SOURCE-SHA256.json`**:
   - Record post-`rustfmt` SHA-256 hashes in `STATE.json -> v1_audit_ratchet` for `seam_09_gpui_canvas_transport_bridge_help` (`help_about.rs`) and `seam_10_rosetta_v2_scvec_v2_and_perceptual_gate` (`real_recording_acoustic_guard_and_healer.rs`, both `scvec_v2_engine.rs` twins), then refresh `spectracraft-mono/SOURCE-SHA256.json`.
4. **Execute `4 GB`-Safe Single-Crate Tests, Clippy `-D warnings` & Governance Gates**:
   - Sequentially with `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/sc-target` and immediate `rm -rf /tmp/sc-target` after each crate:
     - `cargo test -p vc-codec -- --nocapture`
     - `cargo test -p sc-instruments --features multi-codec non_destructive_mirrored_shadow_folder_vault_and_mp3_hybrid_batch_roundtrip -- --nocapture`
     - `cargo test -p sc-reperform --lib`
     - `cargo clippy -p vc-codec -p sc-core -p sc-instruments -p sc-reperform -p sc-qa -p spectracraft-mono --all-targets -- -D warnings`
     - Guard `apps/spectracraft-gpui` behind `awk '/MemTotal/ { exit ($2 >= 12288000 ? 0 : 1) }' /proc/meminfo`
   - Run all four `node scripts/verify-*.mjs` gates.
5. **Re-Patrol Sealed Edits, Close All `11` `fix_<CARD_ID>.json` Receipts & Seal Baseline**:
   - Persist `Rung 5A` patrol checkpoint for `help_about.rs`, `real_recording_acoustic_guard_and_healer.rs`, and the `scvec_v2_engine.rs` twins; close the `8` pending + `3` newly verified `fix_<CARD_ID>.json` receipts (`"status": "closed"`); run `node scripts/fleet-relay.mjs mark-clean-baseline-verified` and confirm `CLEAN ENGINE BASELINE RESTORED — READY FOR ROBERT` (`Ratchet Mismatches == 0`).
