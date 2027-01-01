# VectraCraft VX Player — Modular Architecture & Stage-2 Deep Hardening Handoff

> **Authoritative Standalone Player Specification**: [`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`](./VX_PLAYER_STANDALONE_MASTER_PROMPT.md) (`6,220` lines — complete verbatim `6,071`-line zero-dependency `#![forbid(unsafe_code)]` Rust source listing, `7 / 7` passing unit tests, clean-room VLC-style six-menu cascading top bar, zero-blur `WarmClusterSolidTheme`, clean idle emblem startup, and pure-Rust `WAV` / `MP3` / `FLAC` / `OGG` / `AIFF` / `BWF` / `.vxs` export and import engine).
>
> **Companion Workstation Specification**: [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md) (`vx-workstation-spine`, `vx-stage-sync`, and shared workstation math).

---

## 1. Stage-1 Intake Scope & Live Repository Baseline

Stage 1 Intake staged the standalone **VectraCraft VX Player** specification and sanitized all pre-rebrand repository URLs while intentionally modifying **zero** `.rs` files, **zero** `Cargo.toml` / `Cargo.lock` manifests, **zero** `craft-rig.json` entries, and **zero** `apps/vectracraft-gpui/` or `src-tauri/` modules so Stage 2 Deep Hardening begins from a verified green workspace:

- **CraftRig Release Seal**: `CRAFT_RIG_CONVERGED_GREEN` (`seal=51587558ae82c7782a89b88b`, tier `SANDBOX_HEADLESS_AND_CONTRACT_SEAL`, `craft-rig/VERIFICATION_GATE_RECEIPT.json`).
- **Hardened Crates (`9 / 9` Complete — Superseded Earlier `4 / 9` Snapshot)**:
  1. `crates/vx-qa` (including `crates/vx-qa/src/source_qualification/scorer.rs` already peeled to `1461L` against budget `1468L`, with leaf spoke `scorer_contour.rs`)
  2. `crates/vx-reperform`
  3. `crates/vx-codec`
  4. `crates/vx-core`
  5. `crates/vx-instruments`
  6. `vectracraft-mono`
  7. `apps/vectracraft-gpui` (`audio_canvas.rs` already peeled to `1418L`, budget `1440L`)
  8. `src-tauri` (`src/lib.rs` already peeled to `1420L`, budget `1440L`)
  9. `research/vectracraft-causal-lab`
- **Patrol Coverage**: `609 / 609` `400`-line rooms patrolled cleanly across `docs/FLEET_BATON.json` and `docs/patrol_checkpoints/`.
- **Active Governance**: All four `node scripts/verify-*.mjs` scripts, `node scripts/fleet-relay.mjs status`, and `craft-rig audit-discipline` pass with zero errors.

---

## 2. Spec Reconciliation: Standalone VX Player vs. Unified VX-Stage Prompt

Both master specifications coexist cleanly in `docs/` with a clear authority split:

| Target Crate | Authoritative Specification | Key Architectural Decision |
| :--- | :--- | :--- |
| `crates/vx-workstation-spine` | [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md) | Non-destructive vaulted WAV vs. `~1 MB` vector switchover, 3-level semantic zoom, monotone cubic Bézier solver, 19-mode slow-motion energy law, Smart-WAV `VXD1` landmark relinker, downstream pixel-plugin cache DAG, and `encoderCraft` IPC builder. |
| `crates/vx-stage-sync` | [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md) (shared clock/LTC also embedded inside `VX_PLAYER_STANDALONE_MASTER_PROMPT.md` Section 7) | Exact `705,600,000 Hz` `u64` Flicks clock (`21` frame/refresh rates, `0` integer remainder across `829` years), `SMPTE ST 12-1 / PAL / ST 12-3` bi-phase Manchester LTC codec, `120 Hz` / `240 Hz` QMS-VRR negotiation, and critically damped zero-warble PI PLL. |
| `crates/vx-stage-player` | **[`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`](./VX_PLAYER_STANDALONE_MASTER_PROMPT.md) (SUPERSEDES earlier Liquid-Glass HTML player concept)** | Zero-blur solid GPU quad theme (`WarmClusterSolidTheme`, `uses_backdrop_blur = false`) for 1:1 cross-platform rendering across `GPUI`, `Tauri v2`, and all six OS targets; VLC-faithful six-menu cascading top bar (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`); clean idle golden emblem startup (zero demo clutter, zero face-mounted export buttons); pure-Rust `std`-only multi-format audio export (`WAV 24-bit`, `MP3 320 kbps 48 kHz`, `RFC 9639 FLAC`, `RFC 3533 OGG`, `AIFF 24-bit`, `BWF / RF64`, `.vxs`) + `.m3u8` playlist writer + `.wav` / Smart-WAV `VXD1` / `.vxs` importer; Phase-1 direct desktop bundles (`Linux`, `macOS`, `Windows`) + Phase-2 pre-wired mobile store manifests (`iPadOS`, `iOS`, `Android`). |

---

## 3. CraftRig Line-Ceiling Safe Module Map (`crates/vx-stage-player`)

**Critical `craft-rig.json` Ceiling Warning**: The root `craft-rig.json` enforces `soft_warn_lines: 1200` and `hard_ceiling_lines: 1800` per `.rs` file. Inside [`docs/VX_PLAYER_STANDALONE_MASTER_PROMPT.md`](./VX_PLAYER_STANDALONE_MASTER_PROMPT.md), **Section 8 alone spans `~2,211` lines (`L2456..4666`)**, which exceeds the `1800`-line hard ceiling if placed into one `emblem_and_ui.rs` file.

Decompose `crates/vx-stage-player` into **`8` focused Rust modules (`< 1,150` lines each)** plus `1` integration test file so every single file stays under the `1200`-line soft warning threshold and slices cleanly into `400`-line Clipboard Walk patrol rooms:

| Target File | Source Lines in `VX_PLAYER_STANDALONE_MASTER_PROMPT.md` | Approx. Lines | Responsibility & Public Exports |
| :--- | :--- | :---: | :--- |
| `crates/vx-stage-player/Cargo.toml` | Section 6 Step 1 | `~12L` | Edition `2024`, `license = "LicenseRef-VectraCraft-Source-Available-1.0"`, `[dependencies]` strictly empty (`std`-only). |
| `crates/vx-stage-player/src/lib.rs` | `L183..357` (Header + Section 1) | `~175L` | `#![forbid(unsafe_code)]`, `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]`, shared constants (`FLICKS_PER_SECOND`, `VXS_MAGIC`, `DEFAULT_TILE_SPAN_FLICKS`), `PlayerError`, `ByteSource`, `ByteCursor`, submodule declarations, and flat `pub use` re-exports. |
| `crates/vx-stage-player/src/vxs_engine.rs` | `L358..1477` (Sections 2–6) | `~1,120L` | `SpeakerLayout`, `Lr4BassCrossover` (`70 Hz` LR4 + `+10.00 dB` `SMPTE RP 200` folding for `12.0`), `ModalResonator19`, `DedicatedSubBassResonator`, `VxsManifest`, two-tile (`< 4 MB` RAM) `VxStagePlayer`, `16`-language track routing, and `Aes67RtpPacketizer` (`RFC 3550` `L24`). |
| `crates/vx-stage-player/src/sync_and_ltc.rs` | `L1478..2455` (Section 7) | `~978L` | `FrameRateSpec` (`21`-rate catalog), `SmpteTimecode`, `LtcBiphaseEncoder`, `LtcBiphaseDecoder`, `DisplaySyncPlan`, `negotiate_display_sync`, `VfrPtsTable`, `ProjectorChasePll`, and `From<SyncError> for PlayerError`. |
| `crates/vx-stage-player/src/emblem_and_theme.rs` | `L2456..~2960` (Section 8 Part A) | `~505L` | `WarmClusterSolidTheme` (`uses_backdrop_blur = false`, `0x140F0D`..`0xFAF6F0` `10.06:1+` WCAG AAA), `EMBEDDED_VECTRACRAFT_VX_EMBLEM_RLE_B64` (`192 x 192` floating transparent emblem with `backing_circle: false`, `bevel_ring: false`), `decode_embedded_emblem_rgba`, and pure-Rust `encode_rgba_png` (`RFC 2083`). |
| `crates/vx-stage-player/src/menus_and_modals.rs` | `L~2961..~3860` (Section 8 Part B) | `~900L` | `TopMenuCategory` (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`), `TopSubmenuId`, `AudioExportFormat`, `PlayerModalDialog`, `evaluate_player_clickwrap_eula_gate` (`VCSAL-1.0` Sections 1–7 + `LICENSE-COMMERCIAL.md`), cascading menu builders, and modal document renderers. |
| `crates/vx-stage-player/src/native_ui.rs` | `L~3861..4666` (Section 8 Part C) | `~805L` | `CapillaryMeterBank`, `RustUiBackend` trait, `HeadlessUiCommandRecorder`, `NativeVxPlayerApp` action dispatcher, clean idle emblem stage, docked Playlist (`Ctrl+L`), 5-band Graphic EQ (`Ctrl+E`), and solid GPU quad command emitter. |
| `crates/vx-stage-player/src/turnkey_and_bwf.rs` | `L4667..5201` (Section 9) | `~535L` | `DistributionRolloutPhase` (`Phase1DesktopDirectFromApp` active, `Phase2MobileAppStoresDeferred` pre-wired), `TargetPlatform`, `generate_tauri_v2_turnkey_config_json`, `export_standalone_player_from_desktop_app`, `export_theatrical_bwf_rf64_wav`, and `inspect_bwf_rf64_wav_header`. |
| `crates/vx-stage-player/src/multiformat_io.rs` | `L5202..6015` (Section 10) | `~814L` | `import_simple_audio_bytes` (`.wav`, Smart-WAV `VXD1`, `.vxs`), `encode_stereo_wav_24bit`, `encode_stereo_aiff_24bit`, `encode_stereo_flac_lossless`, `encode_stereo_ogg_lossless`, `encode_stereo_mp3_320kbps_48khz`, `export_player_audio_in_format`, `.m3u8` playlist writer, and `build_synthetic_vxs_test_fixture`. |
| `crates/vx-stage-player/tests/player_verification.rs` | `L6016..6219` (`#[cfg(test)]`) | `~203L` | All `7 / 7` `Result`-returning end-to-end verification tests covering `.vxs` streaming, `LR4` bass routing, `LTC` round-trip, solid theme & clean idle startup, EULA gate, desktop bundle export, and multi-format `WAV`/`MP3`/`FLAC`/`OGG`/`AIFF`/`BWF` encoding. |

---

## 4. Public Trait, Licensing & Studio Integration Seams

1. **Hostile-Input Random-Access Streaming (`ByteSource`)**:
   - Aligns directly with `storytold/craft-libs` (`crates/media`) and guards every `.vxs` and audio container read with explicit allocation caps (`MAX_LANGUAGES = 64`, `MAX_TILES = 65_536`, `MAX_TILE_BYTES = 2 MiB`, `MAX_EVENTS_PER_TILE = 16_384`, `MAX_ACTIVE_VOICES = 32`).
2. **Renderer-Agnostic Solid GPU Quad Backend (`RustUiBackend`)**:
   - Consumed identically by `HeadlessUiCommandRecorder` in deterministic CI tests, `apps/vectracraft-gpui` (`gpui = "=0.2.2"`, `Apache-2.0`) on desktop, and `src-tauri` (`Tauri v2`, `MIT OR Apache-2.0`) for six-platform packaging.
3. **Mirrored Legal & Commercial Governance (`VCSAL-1.0` + Clickwrap EULA)**:
   - `evaluate_player_clickwrap_eula_gate` enforces first-launch legal acknowledgment aligned with root `LICENSE` (`LicenseRef-VectraCraft-Source-Available-1.0`), `LICENSE-COMMERCIAL.md`, `PRIOR_ART_AND_INNOVATION_LEDGER.md`, and `vx_codec::vx_license_and_provenance`.
4. **Companion Studio & Queue Bridges**:
   - `Media -> VectraCraft VX Studio -> Send Job to encoderCraft Queue...` emits JSON-RPC 2.0 `queue.submit` payloads targeting `/tmp/encodercraft-$UID.sock` or `127.0.0.1:8998`.
   - `export_standalone_player_from_desktop_app` provides the turnkey seam for `apps/vectracraft-gpui` and `src-tauri` to materialize desktop player bundles with OS file associations and the `192 x 192` transparent golden emblem.

---

## 5. Stage-2 Deep Hardening Checklist

Execute the following ordered hardening tasks across RAM-safe bites (`<= 3–4` files persisted per bite; `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/craftrig-gate-target` deleted inside the same shell command so container RAM stays `< 2.2 GiB`):

1. **Crate Materialization & Workspace Registration**:
   - Create `crates/vx-stage-player/` following the 8-spoke decomposition in Section 3, register `"crates/vx-stage-player"` in root `Cargo.toml` `[workspace] members`, and add `"crates/vx-stage-player"` to `craft-rig.json` `hardening_target_crates`.
   - Verify `cargo clippy -p vx-stage-player --all-targets -- -D warnings` (`0` warnings) and `cargo test -p vx-stage-player` (`7 / 7` green).
2. **Psychoacoustic Multi-Table `ISO/IEC 11172-3` MP3 Upgrade**:
   - Expand `encode_stereo_mp3_320kbps_48khz` from Huffman Table 1 ternary quantization to full `ISO/IEC 11172-3` Tables `1..15` (`linbits`) plus scalefactor band allocation while preserving `#![forbid(unsafe_code)]`, zero `.unwrap()`, and zero external dependencies.
   - Add real-recording round-trip regression assertions verifying zero decoder errors and bounded spectral distortion.
3. **Pure-Rust Multi-Format Decoder Expansion**:
   - Extend `import_simple_audio_bytes` with native pure-Rust `.flac`, `.aiff`, and `.ogg` (`OggS` + `FLAC` payload) decoding alongside existing `16/24/32-bit` `RIFF`/`RF64`/Smart-WAV `VXD1` and `.vxs` decoding, with hostile-input fuzzing guards on every chunk header and frame boundary.
4. **Live `craft-ipc` Studio <-> Player Cursor & Transport Sync**:
   - Connect `Media -> VectraCraft VX Studio -> Open Media in VectraCraft VX Studio...` over `craft-ipc` so scrubbing, play/pause, A-B looping, or stem soloing mirrors exact `705,600,000 Hz` Flicks timestamps across Studio and Player windows.
5. **Native `GPUI` Window, `Tauri v2` Shell & `cpal` Audio Device Binding**:
   - Bind `NativeVxPlayerApp::render_native_ui` to a dedicated player view in `apps/vectracraft-gpui` (respecting `CraftRig` `< 6,144 MiB` hardware GUI admission rules and `ui_contract_referee.rs`), expose `export_standalone_player_from_desktop_app` in `src-tauri`, and wire a lock-free `cpal` output callback driving `VxStagePlayer::step_audio_block`.
6. **Patrol, Reseal, Verify & Hardening Ledger Seal**:
   - Patrol every `400`-line room across `crates/vx-stage-player/src/*.rs` via `node scripts/fleet-relay.mjs`, run `craft-rig fmt-workspace`, run `craft-rig reseal-hashes --mono-dir vectracraft-mono`, pass all four `node scripts/verify-*.mjs` gates plus `craft-rig audit-discipline`, run `craft-rig verify-green --max-wall-secs 210` (re-invoking if `CRAFT_RIG_VERIFY_SLICE_CHECKPOINTED` exits `0`), record `crates/vx-stage-player` via `craft-rig record-crate-hardened`, and refresh `craft-rig sync-scoreboard` while keeping `v18_human_listening` protected.

---

## 6. Hard Governance Constraints

- **Zero Unsafe & Zero Panic**: `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` in every production module and test file.
- **Zero Model Codenames & Zero Standalone Neuter Pronouns**: Keep all committed repository files free of internal model codenames and free of standalone four-letter neuter singular pronouns; name explicit nouns everywhere.
- **Permissive-Only Dependencies & Pure Native Rust**: Zero `GPL` / `LGPL` / `AGPL` / `MPL-2.0` / `AAX` / `ASIO` dependencies and zero `.py` scripts anywhere in the repository (`crates/vx-stage-player` keeps `[dependencies]` strictly empty).
- **Protected Files**: Leave `GEMINI.md` (`<= 12` lines), `craft-rig/` v0.8.0 governance modules, `.github/workflows/desktop-ci.yml`, and `v18_human_listening` human-ear gate untouched.
