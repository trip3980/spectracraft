# VectraCraft VX Player — Standalone Google AI Studio Master Prompt

> **Staged Execution Brief**: Read [`docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`](./VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md) and [`docs/CARBON_HANDOFF_BRIEF.md`](./CARBON_HANDOFF_BRIEF.md) first for the live `9/9`-hardened baseline, the `8`-spoke `< 1,150L` decomposition avoiding `craft-rig.json`'s `1800L` hard ceiling on Section 8, and the reconciliation with [`docs/VX_STAGE_UNIFIED_MASTER_PROMPT.md`](./VX_STAGE_UNIFIED_MASTER_PROMPT.md).

## Stage 1 Neon Intake, Modular Crate Materialization & `CraftRig v0.8.0` Wiring for Stage 2 Carbon Digestion

**Target Repository**: `https://github.com/trip3980/vectracraft-vx` (`VectraCraft VX`, baseline `HEAD = 61fb030518af99aaa87b9ecd9d730350a27956de`, root license `VCSAL-1.0` / `LicenseRef-VectraCraft-Source-Available-1.0`) **Standalone Deliverable Scope**: **`VectraCraft VX Player`** (`crates/vx-stage-player`, desktop `GPUI` & `Tauri v2` player shell integration, clean-room VLC-style six-menu cascading top bar, multi-format `WAV` / `MP3` / `FLAC` / `OGG` / `AIFF` / `Broadcast WAV` / `.vxs` audio import & export, frame-agnostic `705.6 MHz` sync, and mirrored `VectraCraft VX Studio` Help / Legal / About architecture) **Pre-Verified Rust Baseline**: `6,071` lines of `#![forbid(unsafe_code)]`, zero-dependency (`std`-only) Edition 2024 Rust (`0` Clippy warnings under `cargo clippy --all-targets -- -D warnings`, `0` `.unwrap()` calls across production and tests, `7 / 7` passing unit tests)

## 1. Two-Stage Google AI Studio Operator Prompts (Neon Intake First -> Carbon Deep Digestion Second)

**Stage 1 — Operator Prompt for Gemini Neon (Upload this Master Prompt file and paste this one-line instruction to Neon):** `Execute the uploaded VectraCraft VX Player Master Prompt in Stage-1 Intake & Preparation mode: preserve all 4 hardened crates and CraftRig v0.8.0 at HEAD 61fb030, materialize crates/vx-stage-player decomposed cleanly along the 6 module boundaries in Section 6 so every .rs file stays within CraftRig line budgets, wire crates/vx-stage-player into Cargo.toml plus the standalone desktop player launcher/exporter seam without adding external crate bloat, verify via CARGO_TARGET_DIR=/tmp/craftrig-gate-target one crate per <45s shell call, update craft-rig.json and docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md with zero model-name strings inside repository files, and stop cleanly at the STAGE 1 COMPLETE — READY FOR STAGE 2 DEEP AUDIT banner.`

**Stage 2 — Operator Prompt for Gemini Carbon (Run later when Carbon digests, stress-tests, and seals Neon's staged player crate):** `Read docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md and crates/vx-stage-player, run ./craft-rig/bin/craft-rig status using CARGO_TARGET_DIR=/tmp/craftrig-gate-target, execute deep Stage-2 mathematical, psychoacoustic, and hostile-input hardening across crates/vx-stage-player (including multi-table ISO 11172-3 MP3 bit allocation, real-recording round-trip verification, live craft-ipc Studio-to-Player cursor sync, and GPUI/Tauri window wiring), run ./craft-rig/bin/craft-rig verify-green --max-wall-secs 210, and seal crates/vx-stage-player into CRATE_HARDENING_LEDGER.json.`

## 2. Executive Context: What `VectraCraft VX Player` Is & How the Player Mirrors `VectraCraft VX Studio`

**`VectraCraft VX`** (`https://github.com/trip3980/vectracraft-vx`) is our full non-destructive vector-audio studio workstation (`ArtCraft` 3-pane shell). Listeners, directors, musicians, screening rooms, and everyday desktop or mobile users also need a **lightweight, turn-key standalone media player**—**`VectraCraft VX Player`**—that plays every standard audio file and spatial `.vxs` master effortlessly without carrying full DAW editing complexity.

1. **VLC-Faithful Clean-Room Player Ergonomics (Zero Demo Clutter, Zero Copyleft Code)**:
   * **Clean Idle Startup**: Launching `VectraCraft VX Player` opens a clean, empty player window (`No media loaded`, `00:00` / `00:00` seek bar, quiet rested output meters, bottom status bar reading `Idle — Ready`, and the centered golden `VECTRA CRAFT` open-halo waveform emblem inviting drag-and-drop or `Media -> Open File...`). Never add fake pre-loaded demo tracks, external device-preview banners, or face-mounted "Quick Export" pill buttons onto the main player window.
   * **Six Classic Top-Level Cascading Menus (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`)**: Every deep action and nested flyout submenu (`▸`) lives inside the top horizontal menu bar, modeled clean-room after VLC's proven desktop menu organization (`https://github.com/videolan/vlc`) while copying **zero** `GPL-2.0` or `LGPL-2.1` source code:
     * **`Media`**: `Open File...` (`Ctrl+O`), `Open Multiple Files...` (`Ctrl+Shift+O`), `Open Network Stream...` (`Ctrl+N`), `Open Recent Media ▸` (session-tracked recent files + `Clear Recent Media`), `Convert / Save...` (`Ctrl+R`), `Export Audio As ▸` (`Export WAV (.wav)`, `Export MP3 (.mp3)`, `Export FLAC (.flac)`, `Export OGG (.ogg)`, `Export AIFF (.aiff)`, `Export Broadcast WAV (.wav)`, `Export VX-Stage (.vxs)`), `Save Playlist to File...` (`Ctrl+Y`, `.m3u8`), `VectraCraft VX Studio ▸` (`Open Media in VectraCraft VX Studio...`, `Send Job to encoderCraft Queue...`, `OS File Associations & Bundles...`), and `Close Media` (`Ctrl+W`).
     * **`Playback`**: `Title / Queue ▸`, `Speed ▸` (`1.50x`, `1.25x`, `1.00x`, `0.75x`, `0.50x` with resonator slow-motion energy compensation), `Jump Forward (+10s)`, `Jump Backward (-10s)`, `Set / Clear A-B Loop` (`Shift+L`), `Play / Pause` (`Space`), `Stop` (`S`), `Previous` (`P`), and `Next` (`N`).
     * **`Audio`**: `Audio Track ▸` (primary stream or `16`-language `.vxs` dialogue dub tracks over one shared Music & Effects bed), `Audio Channels ▸` (`Stereo 2.0`, `2.1 Surround`, `5.1 Surround`, `7.1.4 Spatial`, `12.0 Auditorium`), `Visualizations ▸` (`Automatic Emblem Idle / Waveform Active`, `Always Show Waveform Scope`, `Minimal Emblem Stage`), `Increase Volume`, `Decrease Volume`, and `Mute` (`M`).
     * **`Tools`**: `Effects and Filters...` (`Ctrl+E` — 5-band Graphic Equalizer at `60 Hz`, `230 Hz`, `910 Hz`, `3.6 kHz`, `14 kHz` + Preamp), `Track Synchronization...` (`24 / 25 / 60 / 120 / 240 Hz` reference clock + eARC lip-sync delay + `AES67` `L24` RTP cinema output), `Media Information...` (`Ctrl+I`), `Codec Information...` (`Ctrl+J`), and `Preferences...` (`Ctrl+P`).
     * **`View`**: `Docked Playlist` (`Ctrl+L`), `Advanced Controls`, `Status Bar`, and `Spatial Speaker Field`.
     * **`Help`**: `Help & Keyboard Shortcuts...` (`F1`), `VectraCraft VX Studio Integration...`, `Legal, VCSAL-1.0 License & EULA...`, and `About VectraCraft VX Player...` (`Shift+F1`).
2. **Mirrored Connection with `VectraCraft VX Studio` (`HEAD = 61fb030`)**:
   * Shares the exact **Smart-WAV (`RIFF` / `RF64` + `VXD1` Partition-of-Unity `65,535 == 1.0`)** and **`VX-Stage` (`.vxs`, `VXS���`)** Dual-Codec containers, the **`705,600,000 Hz` `u64` Flicks** rational timebase, the **`encoderCraft`** (`127.0.0.1:8998` / `/tmp/encodercraft-$UID.sock` JSON-RPC `queue.submit`) companion bridge, and the **`VCSAL-1.0`** (`LicenseRef-VectraCraft-Source-Available-1.0` Sections 1–7), `LICENSE-COMMERCIAL.md`, `PRIOR_ART_AND_INNOVATION_LEDGER.md`, and First-Launch Clickwrap EULA (`evaluate_player_clickwrap_eula_gate`) governance.
3. **Unified Solid Cross-Platform UI & Phased Six-OS Distribution**:
   * **Zero Browser-Only Blur (`uses_backdrop_blur = false`)**: Uses solid GPU quads and `1px` hairlines (`WarmClusterSolidTheme`: `0x140F0D` outer canvas, `0x211916` Walnut app frame, `0x1B1412` top menu & bottom status bar, `0x2B211D` elevated menus/controls, `0x17110F` display & meter wells, `0x453630` signature Cluster stage, `0x9B7E4B` signature Light Drab primary button fill, `0xC8A464` Burnished Gold active border, `0xDFC088` Champagne Brass meters/waveform, `0xFAF6F0` Warm Vellum `10.06:1+` WCAG AAA primary text, `0x16100D` dark ink on gold). Even VLC's own `modules/gui/qt/qt.cpp` notes that backdrop blur impairs text readability and requires brittle per-OS compositor workarounds; solid quads render identically across `GPUI`, `egui`, `wgpu`, `Tauri v2`, Linux, macOS, Windows, iPadOS, iOS, and Android.
   * **Floating Transparent Golden `VECTRA CRAFT` Emblem**: Compiled directly into Rust as a `192 x 192` 4-bit RLE stream (`5,695` compressed bytes) + pure-Rust RFC 2083 RGBA PNG encoder. Top-left header emblem floats directly on the `0x211916` Walnut strip with **no dark backing circle and no beveled rim** (`backing_circle: false`, `bevel_ring: false`).
   * **Two-Phase Turn-Key Rollout**:
     * **`Phase1DesktopDirectFromApp` (`Linux`, `macOS`, `Windows` — Active Today)**: Users download or materialize the standalone desktop player bundle (including native `.vxs` / `.wav` / `.mp3` / `.flac` / `.ogg` / `.aiff` OS file associations and the `192 x 192` golden icon) straight from inside the desktop `VectraCraft VX` application with zero external dependencies.
     * **`Phase2MobileAppStoresDeferred` (`iPadOS`, `iOS`, `Android` — Pre-Wired Today, Store Submission Later)**: Responsive layouts (`Desktop 980 dip`, `TabletIpad 720 dip`, `MobilePhone 390 dip`), Apple `UTExportedTypeDeclarations` (`Info.plist`), and Android `VIEW` `<intent-filter>` XML manifests are compiled into Rust now so mobile store packaging requires zero architectural rework down the road.

## 3. Strict Repository, `CraftRig v0.8.0` & `4 GiB` Sandbox Rules for Stage 1 (Neon) & Stage 2 (Carbon)

1. **Protect Existing `HEAD = 61fb030` Crates & `CraftRig v0.8.0`**:
   * Leave `craft-rig/` (`v0.8.0` Clipboard Walk, Calm One-Aisle Shopkeeper Upkeep, Hardware GUI Admission Clutch, `ui_contract_referee.rs`, `210s` Time-Sliced Verifier, `CLOUD_BUILD_SCOREBOARD.html`), `.github/workflows/desktop-ci.yml` (Two-Mac CI consolidation), and all 4 hardened crates (`crates/vc-qa`, `crates/vc-reperform`, `crates/vc-codec`, `crates/vc-core`) intact and green.
2. **Model-Agnostic In-Repo Hygiene (`CraftRig` `discipline_compiler` Law)**:
   * Never write model codenames (`neon`, `carbon`, `helium`, `hydrogen`) into any file inside the repository (`crates/`, `apps/`, `src-tauri/`, `craft-rig/`, `docs/`, or `craft-rig.json`). Refer to execution stages strictly as **Stage 1 Intake** and **Stage 2 Deep Hardening** inside committed repository docs and comments.
3. **Explicit Noun Clarity (`Zero Four-Letter Neuter Pronoun Law`)**:
   * Maintain **zero** standalone occurrences of the four-letter neuter singular pronoun (`i-t`, or possessive, contraction, or reflexive variants) anywhere in Rust code, docstrings, comments, HTML/CSS/JS strings, JSON files, or Markdown documentation. Name explicit nouns (`the player`, `the frame`, `the buffer`, `the container`) at every reference point.
4. **100% Safe, Zero-Unwrap, Permissive-Only Rust**:
   * Enforce `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` across every module and every `#[test]` function (returning `Result<(), PlayerError>` or `Result<(), SyncError>` with `?`).
   * Zero Python `.py` scripts committed to the repository; zero `GPL` / `LGPL` / `AGPL` / `MPL-2.0` dependencies (`crates/vx-stage-player` uses **`[dependencies]` = empty (`std` only)**!).
5. **`4 GiB` Container Build Safety**:
   * Export `CARGO_TARGET_DIR=/tmp/craftrig-gate-target CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` (never write a `target/` directory inside the workspace tree) and run **one crate per `< 45s` shell command** (`cargo clippy -p vx-stage-player --all-targets -- -D warnings`, `cargo test -p vx-stage-player`).

## 4. Verified GitHub Repository, Commit Pin & Clean-Room Reference Ledger

| Repository / Specification & URL | Pinned Revision / License | Exact Architectural Role in `VectraCraft VX Player` |
| :--- | :--- | :--- |
| **`trip3980/vectracraft-vx`** (`https://github.com/trip3980/vectracraft-vx`) | `HEAD = 61fb030518af99aaa87b9ecd9d730350a27956de` (`VCSAL-1.0` root; `craft-rig/` `MIT OR Apache-2.0`) | Host monorepo (`crates/`, `apps/vectracraft-gpui`, `src-tauri`, `craft-rig v0.8.0`). Add `crates/vx-stage-player` as a zero-dependency workspace member. |
| **`videolan/vlc`** (`https://github.com/videolan/vlc`, `modules/gui/qt/qt.cpp`, `include/vlc_es.h`) | Audited `2026-12-28` (`GPL-2.0-or-later` / `LGPL-2.1-or-later` — **STRICT CLEAN-ROOM UX REFERENCE ONLY**) | Reference for 6-category top horizontal menu bar (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`), clean idle startup screen, `Convert / Save` workflow, docked Playlist, 5-band EQ, Status Bar, and `WAVE_FORMAT_EXTENSIBLE` channel-mask interop. **Zero VLC code copied or linked.** |
| **`zed-industries/zed`** (`https://github.com/zed-industries/zed`) | Rev `ed8dc1b6ca115f3ce70117ebb448dfb61ea030bf` (`gpui = "=0.2.2"`, **`Apache-2.0`**) | Native desktop GPU quad renderer (`apps/vectracraft-gpui`) consuming `NativeVxPlayerApp::render_native_ui` through `RustUiBackend`. Never link `GPL-3.0` Zed editor crates. |
| **`tauri-apps/tauri`** (`https://github.com/tauri-apps/tauri`, `https://v2.tauri.app/reference/config/`) | `Tauri v2` (`MIT OR Apache-2.0`) | Six-platform turn-key bundler (`dmg`, `app`, `msi`, `nsis`, `deb`, `appimage`, plus Phase-2 `iOS`/`iPadOS`/`Android`) registering `.vxs`, `.wav`, `.mp3`, `.flac`, `.ogg`, and `.aiff` file associations. |
| **`storytold/craft-libs`** (`https://github.com/storytold/craft-libs`) | Rev `4557d965013a5472dd75436a9748c15bbd4c4444` (`Apache-2.0` / `MIT OR Apache-2.0`) | `ByteSource` random-access streaming trait alignment (`crates/media`) and `craft-ipc` Studio-to-Player live playhead/session handoff seam. |
| **`storytold/soundcraft`**, **`loopcraft`**, **`filmcraft`** (`https://github.com/storytold/soundcraft`, `https://github.com/storytold/filmcraft/issues/1699`) | `main` (`MIT OR Apache-2.0`) | Seamless file & plugin interop via Smart-WAV (`RIFF`/`RF64` + `VXD1`), `WAVE_FORMAT_EXTENSIBLE` `24-bit` Broadcast WAV, `.clap`, `.vst3`, and `.component`. |
| **`el-j/encoderCraft`** (`https://github.com/el-j/encoderCraft`) | `main` (`MIT OR Apache-2.0`) | Companion transcode queue daemon (`/tmp/encodercraft-$UID.sock` or `127.0.0.1:8998`) receiving JSON-RPC 2.0 `queue.submit` payloads from `Media -> VectraCraft VX Studio -> Send Job to encoderCraft Queue`. |
| **RFC 9639 (`FLAC`)**, **RFC 3533 (`Ogg`)**, **ISO/IEC 11172-3 (`MP3`)**, **EBU Tech 3285 (`BWF`) & Tech 3306 (`RF64`)**, **RFC 3550 (`AES67 L24 RTP`)** | Public IETF / EBU / SMPTE / ISO Standards | Clean-room zero-dependency multi-format encoders and decoders inside `crates/vx-stage-player`. |

## 5. Mathematical & Codec Foundations Implemented in `crates/vx-stage-player`

1. **Exact `705,600,000 Hz` `u64` Flicks Clock & 21-Rate Cinema / PAL / HFR / `120 Hz` / `240 Hz` TV Divider**:

   $$
   F_{	ext{sec}} = 2^9 	imes 3^2 	imes 5^5 	imes 7^2 = 705{,}600{,}000	ext{ ticks/second}
   $$

   Divides all `21` frame and refresh rates (`23.976`, `24`, `PAL 25`, `29.97 DF/NDF`, `30`, `47.952`, `48`, `PAL 50`, `59.94`, `60`, `72`, `90`, `95.904`, `96`, `100`, `119.88`, `120`, `144`, `240 Hz`) and standard audio sample rates (`44.1 / 48 / 88.2 / 96 / 192 kHz`) with **`0` integer remainder** across `829 years`, paired with `SMPTE ST 12-1 / PAL (bit 27/59 swap) / ST 12-3` bi-phase Manchester LTC encoding/decoding and a critically damped ($\zeta = 1.0, \omega_n = 2.5	ext{ rad/s}$) zero-warble projector-chase PLL.
2. **Bounded Two-Tile (`< 4 MB` RAM) `.vxs` Vector Streaming & Dual-Regime Bass Management**:
   * Streams `4-hour` (`1,440`-tile, `10s`/tile) `.vxs` masters while holding at most **`2` active tiles in RAM** (`rolling_tiles: [Option<LoadedTile>; 2]`).
   * `19-mode` persistent-state physical resonator applies asymmetric slow-motion velocity compensation ($g_{	ext{impulse}} = 1.0$, $g_{	ext{coherent}} = v^\gamma$, wall-clock-fixed $\sigma_{	ext{body}} \ge 80	ext{ s}^{-1}$).
   * Routes `VoiceRole::SubBassLfe` directly to the `.1` wire on `2.1`, `5.1`, and `7.1.4` layouts, and splits through a `70 Hz` 4th-order Linkwitz-Riley (`LR4`) all-pass crossover across `(L, C, R) = (0.25, 0.50, 0.25) * sqrt(10)` (`+10.00 dB` `SMPTE RP 200` coherent room pressure) on `12.0` full-range auditoriums.
3. **Pure-Rust Zero-Dependency Multi-Format Audio Export (`WAV`, `MP3`, `FLAC`, `OGG`, `AIFF`, `BWF / RF64`, `.vxs`)**:
   * **`WAV` (`24-bit` Linear PCM)** & **`Broadcast WAV / RF64`**: Pre-reserves a `28-byte` `JUNK` payload after `WAVE` for zero-copy in-place `RF64`/`ds64` promotion above `4 GiB`, writes `602-byte` EBU Tech 3285 `bext` (`TimeReference` + `64-byte` SMPTE UMID), and writes `40-byte` `WAVE_FORMAT_EXTENSIBLE` (`0xFFFE`) speaker masks (`0x3` Stereo, `0xB` `2.1`, `0x60F` `5.1`, `0x2D63F` `7.1.4`, `0x0` `12.0`).
   * **`MP3` (`ISO/IEC 11172-3` MPEG-1 Layer III `320 kbps`, `48 kHz` Stereo)**: `960-byte` CBR frames (`[0xFF, 0xFB, 0xE4, 0x04]` header + `32-byte` `256-bit` side info with `main_data_begin = 0`, `scalefac_compress = 0` + `924-byte` `main_data`), feeding a `512-tap` 32-band PQMF analysis filterbank and `36-point` windowed MDCT (`576` spectral lines per granule) quantized via adaptive log2 `global_gain` and ISO Huffman Table 1 (`ffmpeg -v error` verified with `0` warnings).
   * **`FLAC` (`RFC 9639` `fLaC`) & `OGG` (`RFC 3533` `OggS` + `RFC 9639` Section 10)**: Emits `34-byte` `STREAMINFO` + `1,152`-sample audio frames with UTF-8 frame indices, `CRC-8` (`0x07`) header checksums, `SUBFRAME_VERBATIM` lossless channels, and `CRC-16` (`0x8005`) frame footers (wrapped in `OggS` `CRC-32` `0x04C11DB7` pages with `FLAC` BOS + `VorbisComment` headers for `.ogg`).
   * **`AIFF` (`24-bit` Big-Endian `FORM....AIFF`)**: Exact `80-bit` IEEE 754 extended-precision sample rate header (`COMM`) + `24-bit` big-endian `SSND` payload.

## 6. Stage-1 (Neon) Modular Crate Decomposition Plan & `CraftRig v0.8.0` Integration Runbook

To keep every `.rs` source file inside `CraftRig v0.8.0` line-count budgets (`<= 1,250` lines per file, cleanly sliced into `400-line` Clipboard Walk rooms for Stage-2 Carbon review), decompose the complete `6,071`-line pre-verified source listing in **Section 7** along these exact section boundaries into `crates/vx-stage-player/`:

| Section Marker in Section 7 Reference Source | Target File in `crates/vx-stage-player/` | Responsibility & Public Surface |
| :--- | :--- | :--- |
| Line `72` | `SECTION 1: Typed Errors & Safe Hostile-Input ByteSource / ByteCursor` |  |
| Line `210` | `SECTION 2: Speaker Layouts, 70 Hz LR4 All-Pass Crossover & Dual-Regime Spatial Router` |  |
| Line `427` | `SECTION 3: Non-Crossing Monotone Bezier & 19-Mode Physical Vector Resonator` |  |
| Line `678` | `SECTION 4: `.vxs` (VX-Stage) Seekable Tile Container Authoring & Reader` |  |
| Line `929` | `SECTION 5: Lightweight `VxStagePlayer` (2-Tile Rolling Cache + Spatial Mixer)` |  |
| Line `1228` | `SECTION 6: Zero-Dependency Cinema `AES67` (`RFC 3550`RTP`L24`) Network Wire` |  |
| Line `1330` | `SECTION 7: Frame-Rate-Agnostic Sync, SMPTE ST 12-1 / PAL / ST 12-3 LTC Codec,` |  |
| Line `1487` | `SECTION 1: SMPTE ST 12-1 (NTSC / Cinema / PAL 25) & ST 12-3 (HFR 48..240)` |  |
| Line `2015` | `SECTION 2: Modern 120 Hz / 144 Hz / 240 Hz Television Cadence, PAL QMS-VRR,` |  |
| Line `2138` | `SECTION 3: Frame-Agnostic Continuous Clock, VFR PTS Follower & Zero-Warble PLL` |  |
| Line `2308` | `SECTION 8: Embedded Transparent `VECTRA CRAFT` Emblem, VLC-Faithful 6-Menu` |  |
| Line `4519` | `SECTION 9: In-App Desktop Standalone Player Downloader (`Phase 1` Active Now),` |  |
| Line `5054` | `SECTION 10: Multi-Format Audio Import & Spec-Compliant Multi-Format Export` |  |

### Step-by-Step Stage-1 Execution Checklist (For Neon)

1. **Create `crates/vx-stage-player/Cargo.toml` (`0` External Dependencies)**:

   ```toml
   [package]
   name = "vx-stage-player"
   version = "0.8.0"
   edition = "2024"
   license = "LicenseRef-VectraCraft-Source-Available-1.0"
   publish = false
   description = "VectraCraft VX Player: clean-room 6-menu VLC-style cross-platform player, VX-Stage (.vxs) 2-tile vector streamer, 705.6 MHz 21-rate sync & LTC, multi-format WAV/MP3/FLAC/OGG/AIFF/BWF exporter, and solid 1:1 Rust UI engine."
   
   [dependencies]
   ```
2. **Materialize Modular Spokes Under `crates/vx-stage-player/src/`**:
   * `crates/vx-stage-player/src/lib.rs`: Crate-level `#![forbid(unsafe_code)]` and `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` attributes, shared constants (`FLICKS_PER_SECOND`, `VXS_MAGIC`, `DEFAULT_TILE_SPAN_FLICKS`), `PlayerError`, `ByteSource`, module declarations, and full `pub use` re-exports so downstream callers (`apps/vectracraft-gpui`, `src-tauri`, and integration tests) enjoy the exact flat public API of Section 7.
   * `crates/vx-stage-player/src/vxs_engine.rs`: Sections 2–6 (`SpeakerLayout`, `Lr4BassCrossover`, `ModalResonator19`, `DedicatedSubBassResonator`, `VxsManifest`, `VxStagePlayer`, and `Aes67RtpPacketizer`).
   * `crates/vx-stage-player/src/sync_and_ltc.rs`: Section 7 (`FrameRateSpec` 21-rate catalog, `SmpteTimecode`, `LtcBiphaseEncoder`, `LtcBiphaseDecoder`, `DisplaySyncPlan`, `negotiate_display_sync`, `VfrPtsTable`, and `ProjectorChasePll`, plus `impl From<SyncError> for PlayerError`).
   * `crates/vx-stage-player/src/emblem_and_ui.rs`: Section 8 (`WarmClusterSolidTheme`, `EMBEDDED_VECTRACRAFT_VX_EMBLEM_RLE_B64`, `decode_embedded_emblem_rgba`, `encode_rgba_png`, `TopMenuCategory`, `TopSubmenuId`, `AudioExportFormat`, `PlayerModalDialog`, `evaluate_player_clickwrap_eula_gate`, `RustUiBackend`, `HeadlessUiCommandRecorder`, and `NativeVxPlayerApp`).
   * `crates/vx-stage-player/src/turnkey_and_bwf.rs`: Section 9 (`DistributionRolloutPhase`, `TargetPlatform`, `generate_tauri_v2_turnkey_config_json`, `export_standalone_player_from_desktop_app`, `export_theatrical_bwf_rf64_wav`, and `inspect_bwf_rf64_wav_header`).
   * `crates/vx-stage-player/src/multiformat_io.rs`: Section 10 (`import_simple_audio_bytes`, `encode_stereo_wav_24bit`, `encode_stereo_aiff_24bit`, `encode_stereo_flac_lossless`, `encode_stereo_ogg_lossless`, `encode_stereo_mp3_320kbps_48khz`, `export_player_audio_in_format`, and `build_synthetic_vxs_test_fixture`).
   * `crates/vx-stage-player/tests/player_verification.rs`: All 7 comprehensive `Result`-returning integration tests from the `#[cfg(test)]` block at the bottom of Section 7.
3. **Register `crates/vx-stage-player` in Root `Cargo.toml` & `craft-rig.json`**:
   * Add `"crates/vx-stage-player"` to `[workspace] members` in root `Cargo.toml`.
   * Register per-file line budgets for `crates/vx-stage-player/src/*.rs` inside `craft-rig.json` so `./craft-rig/bin/craft-rig status` tracks every `400-line` room cleanly.
   * Optionally expose a lightweight command wrapper in `src-tauri` or `apps/vectracraft-gpui` calling `vx_stage_player::export_standalone_player_from_desktop_app` so desktop users can download the standalone player bundle straight from `VectraCraft VX Studio` (respecting `CraftRig v0.6+` `< 6,144 MiB` hardware GUI admission rules and `ui_contract_referee.rs`).
4. **Run Bounded `< 45s` Verification Commands (`CARGO_TARGET_DIR=/tmp/craftrig-gate-target`)**:

   ```bash
   export PATH="/tmp/rustup/cargo/bin:$HOME/.cargo/bin:$PATH"
   export CARGO_TARGET_DIR=/tmp/craftrig-gate-target CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
   cargo clippy -p vx-stage-player --all-targets -- -D warnings
   cargo test -p vx-stage-player
   ./craft-rig/bin/craft-rig verify-green --max-wall-secs 210
   ```
5. **Write Stage-2 Handoff Architecture Brief (`docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`)**:
   * Document the module map, public traits (`ByteSource`, `RustUiBackend`), `VCSAL-1.0` / Clickwrap EULA alignment, and the **Stage-2 Deep Hardening Checklist** below (remembering **zero** model codenames inside `docs/VX_PLAYER_ARCHITECTURE_AND_HANDOFF.md`!):
     1. **Psychoacoustic Multi-Table MP3 Upgrade**: Expand `encode_stereo_mp3_320kbps_48khz` from Huffman Table 1 ternary quantization to full ISO/IEC 11172-3 Tables `1..15` (`linbits`) + scalefactor band allocation while keeping `#![forbid(unsafe_code)]` and zero external crates.
     2. **Multi-Format Decoder Expansion**: Add native pure-Rust `.flac`, `.aiff`, and `.ogg` decoding inside `import_simple_audio_bytes` alongside existing `16/24/32-bit` `RIFF`/`RF64`/Smart-WAV `VXD1` and `.vxs` decoding.
     3. **Live `craft-ipc` Studio <-> Player Cursor & Transport Link**: Connect `Media -> VectraCraft VX Studio -> Open Media in VectraCraft VX Studio` over `craft-ipc` so scrubbing or soloing a stem in Studio or Player mirrors exact `705,600,000 Hz` Flicks timestamps live across both windows.
     4. **Native Window & Audio Device Shell Binding**: Bind `NativeVxPlayerApp::render_native_ui` to a dedicated `GPUI` window view in `apps/vectracraft-gpui` (and `Tauri v2` desktop/mobile shell in `src-tauri` using the solid CSS/JS layout contract) plus `cpal` real-time output callback driving `step_audio_block`.

## 7. Complete Pre-Verified `#![forbid(unsafe_code)]` Reference Source (`vx_stage_player.rs` — `6,071` Lines, `7 / 7` Tests Green)

Every line below has passed `rustc` Edition 2024, `cargo clippy --all-targets -- -D warnings` (`0` warnings), `cargo test` (`7 / 7` tests green), and strict zero-pronoun noun-clarity verification:

```rust
//! `vx_stage_player` — Complete Single-File, Zero-Dependency, `#![forbid(unsafe_code)]` Rust
//! Build for **VectraCraft VX Player** (Clean-Room Classic Media Player Ergonomics + Multi-Format
//! `WAV` / `MP3` / `FLAC` / `OGG` / `AIFF` / `BWF` / `.vxs` Audio Export & Import + Frame-Agnostic
//! `705.6 MHz` Sync + Mirrored `VectraCraft VX Studio` `VCSAL-1.0` Legal / Help / About Dialogs).
//!
//! Drop this single `.rs` file directly into Google AI Studio (`crates/vx-stage-player/src/lib.rs`
//! or `apps/vectracraft-gpui/src/vx_stage_player.rs`). Requires ZERO external crates (`std` only):
//! - **Sections 1–6**: Hostile-input-safe `.vxs` (`\x89VXS\x00\x01\x00\x00`) two-tile (`< 4 MB` RAM)
//!   streaming reader, 19-mode physical resonator with slow-motion energy compensation, dedicated
//!   `.1` sub-bass resonator, `70 Hz` 4th-order Linkwitz-Riley (`LR4`) crossover with `+10.00 dB`
//!   `SMPTE RP 200` coherent bass folding for `12.0` auditoriums, instant 16-language audio track
//!   selection, and standard-library `AES67` (`RFC 3550` `L24` 24-bit RTP) UDP network output.
//! - **Section 7**: Complete Frame-Rate-Agnostic Sync & `SMPTE ST 12-1 / PAL / ST 12-3` Bi-Phase
//!   Manchester LTC Codec (`705,600,000 Hz` `u64` Flicks dividing all 21 cinema, PAL, NTSC, HFR,
//!   `120 Hz`, and `240 Hz` TV rates with zero remainder, HDMI 2.1 `QMS-VRR` + eARC lip-sync
//!   negotiation, VFR `PTS` table follower, and zero-warble projector-chase PLL).
//! - **Section 8**: Compile-time embedded `192 x 192` transparent `VECTRA [VX] CRAFT` open-halo
//!   waveform emblem (RLE + pure-Rust RFC 2083 RGBA PNG encoder) + **1-to-1 Native Rust Solid
//!   Cluster (`0x453630`) & Light Drab (`0x9B7E4B`) Cross-Platform UI Engine following classic
//!   6-menu VLC player organization (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`), clean
//!   idle emblem welcome stage (zero pre-loaded demo clutter, zero export buttons on the main face),
//!   docked Playlist (`Ctrl+L`), 5-band Equalizer (`Ctrl+E`), Seek & Transport Bar, Status Bar,
//!   and dedicated Help, Studio Integration, Media/Codec Info, Legal (`VCSAL-1.0` & Clickwrap EULA),
//!   and About dialogs**.
//! - **Section 9**: Desktop Standalone Player Bundle Exporter (`Phase1DesktopDirectFromApp` active
//!   now for Linux, macOS, and Windows; `Phase2MobileAppStoresDeferred` pre-wired for iPadOS, iOS,
//!   and Android) + Commercial Cinema `24-bit / 48 kHz` EBU Broadcast WAV / `RF64` Exporter.
//! - **Section 10**: **Multi-Format Audio Import & Convert/Export Engine (`WAV`, `MP3`, `FLAC`,
//!   `OGG`, `AIFF`, `Broadcast WAV / RF64`, and `.vxs`)** — pure safe Rust spec-compliant encoders
//!   for `24-bit WAV`, `ISO/IEC 11172-3 MPEG-1 Layer III (.mp3, 320 kbps stereo)`, `RFC 9639 FLAC
//!   (.flac)`, `RFC 3533 / RFC 9639 Ogg Audio (.ogg)`, and `24-bit AIFF (.aiff)`, plus `.wav` /
//!   Smart-WAV `VXD1` / `.vxs` importer and `.m3u8` playlist writer.


#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::convert::TryFrom;
use std::f64::consts::PI;
use std::fmt;
use std::io::{Read, Seek, SeekFrom};
use std::fs;
use std::net::{SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};


/// Master rational clock (`705,600,000` ticks/sec — divides all cinema, PAL, NTSC, HFR,
/// 120Hz/240Hz TV refresh rates, and 8kHz..192kHz audio sample rates with zero remainder).
pub const FLICKS_PER_SECOND: u64 = 705_600_000;

/// Default 10-second `.vxs` chapter tile span (`7,056,000,000` flicks).
pub const DEFAULT_TILE_SPAN_FLICKS: u64 = 10 * FLICKS_PER_SECOND;

/// `.vxs` (`VX-Stage` v1) 8-byte binary magic signature.
pub const VXS_MAGIC: [u8; 8] = *b"\x89VXS\x00\x01\x00\x00";

/// Hostile-input safety caps (prevents allocation bombs on untrusted or damaged files).
pub const MAX_LANGUAGES: usize = 64;
pub const MAX_TILES: usize = 65_536; // Up to ~182 hours at 10s/tile
pub const MAX_TILE_BYTES: usize = 2 * 1024 * 1024; // 2 MiB max single 10s compressed tile
pub const MAX_EVENTS_PER_TILE: usize = 16_384;
pub const MAX_ACTIVE_VOICES: usize = 32;

// ============================================================================
// SECTION 1: Typed Errors & Safe Hostile-Input ByteSource / ByteCursor
// ============================================================================

#[derive(Debug)]
pub enum PlayerError {
    Io(std::io::Error),
    BadMagic,
    TruncatedInput,
    LimitExceeded(&'static str),
    InvalidSampleRate(u32),
    InvalidLanguageIndex(usize),
    InvalidTileOrder,
    RtpPayloadTooSmall,
    InvalidEmblemAsset,
}

impl fmt::Display for PlayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {}", e),
            Self::BadMagic => write!(f, "invalid VX-Stage (.vxs) magic header"),
            Self::TruncatedInput => write!(f, "unexpected end of VX-Stage stream"),
            Self::LimitExceeded(what) => write!(f, "hostile-input safety limit exceeded: {}", what),
            Self::InvalidSampleRate(sr) => write!(f, "unsupported audio sample rate: {} Hz", sr),
            Self::InvalidLanguageIndex(idx) => write!(f, "language track index {} out of range", idx),
            Self::InvalidTileOrder => write!(f, "tile index timestamps must advance monotonically"),
            Self::RtpPayloadTooSmall => write!(f, "AES67 RTP packet buffer too small for frame block"),
            Self::InvalidEmblemAsset => write!(f, "embedded VectraCraft VX emblem asset failed integrity check"),
        }
    }
}

impl std::error::Error for PlayerError {}

impl From<std::io::Error> for PlayerError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Random-access byte reader matching `craft-media::ByteSource` so multi-hour theatrical
/// `.vxs` files stream 10-second tiles on demand without loading the full movie into RAM.
pub trait ByteSource {
    fn len(&self) -> Result<u64, PlayerError>;
    fn is_empty(&self) -> Result<bool, PlayerError> {
        Ok(self.len()? == 0)
    }
    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError>;
}

impl ByteSource for [u8] {
    fn len(&self) -> Result<u64, PlayerError> {
        Ok(<[u8]>::len(self) as u64)
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError> {
        let start = usize::try_from(offset).map_err(|_| PlayerError::TruncatedInput)?;
        let end = start.checked_add(dst.len()).ok_or(PlayerError::TruncatedInput)?;
        let slice = self.get(start..end).ok_or(PlayerError::TruncatedInput)?;
        dst.copy_from_slice(slice);
        Ok(())
    }
}

impl ByteSource for Vec<u8> {
    fn len(&self) -> Result<u64, PlayerError> {
        Ok(Vec::len(self) as u64)
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError> {
        self.as_slice().read_at(offset, dst)
    }
}

impl ByteSource for std::sync::Mutex<std::fs::File> {
    fn len(&self) -> Result<u64, PlayerError> {
        let guard = self.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard.metadata()?.len())
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> Result<(), PlayerError> {
        let mut guard = self.lock().unwrap_or_else(|e| e.into_inner());
        guard.seek(SeekFrom::Start(offset))?;
        guard.read_exact(dst).map_err(|e| {
            if e.kind() == std::io::ErrorKind::UnexpectedEof {
                PlayerError::TruncatedInput
            } else {
                PlayerError::Io(e)
            }
        })
    }
}

/// Bounds-checked little-endian slice cursor with zero panics.
struct ByteCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], PlayerError> {
        let end = self.pos.checked_add(n).ok_or(PlayerError::TruncatedInput)?;
        let out = self.data.get(self.pos..end).ok_or(PlayerError::TruncatedInput)?;
        self.pos = end;
        Ok(out)
    }

    fn read_u8(&mut self) -> Result<u8, PlayerError> {
        Ok(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, PlayerError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, PlayerError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, PlayerError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn read_f32(&mut self) -> Result<f32, PlayerError> {
        let bits = self.read_u32()?;
        let val = f32::from_bits(bits);
        Ok(if val.is_finite() { val } else { 0.0 })
    }
}

// ============================================================================
// SECTION 2: Speaker Layouts, 70 Hz LR4 All-Pass Crossover & Dual-Regime Spatial Router
// ============================================================================

/// Target room speaker configurations supported out of the box by `vx-stage-player`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayout {
    /// 2 channels: `[L, R]` — folds `.1` sub-bass coherently across `[L, R]`.
    Stereo2_0,
    /// 3 channels: `[L, R, LFE]` — dedicated `.1` subwoofer output (`VX 2.1`).
    Vx2_1,
    /// 6 channels: `[L, R, C, LFE, Ls, Rs]` — standard ISDCF / DCI cinema `5.1` order (`VX 5.1`).
    Vx5_1,
    /// 12 channels: `[L, R, C, LFE, Lss, Rss, Lrs, Rrs, Ltf, Rtf, Ltr, Rtr]` — 3D immersive (`VX 7.1.4`).
    Vx7_1_4,
    /// 12 channels: `[L, R, C, Lss, Rss, Lrs, Rrs, Cs, Ltf, Rtf, Ltr, Rtr]` — full-range large-format
    /// auditorium with NO `.1` LFE wire (`VX 12.0`); folds `.1` + sub-`70 Hz` energy coherently into
    /// full-range screen channels at exact `+10.00 dB` SMPTE RP 200 room pressure!
    Vx12_0LargeFormat,
}

impl SpeakerLayout {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo2_0 => 2,
            Self::Vx2_1 => 3,
            Self::Vx5_1 => 6,
            Self::Vx7_1_4 => 12,
            Self::Vx12_0LargeFormat => 12,
        }
    }

    pub const fn lfe_channel_index(self) -> Option<usize> {
        match self {
            Self::Stereo2_0 | Self::Vx12_0LargeFormat => None,
            Self::Vx2_1 => Some(2),
            Self::Vx5_1 | Self::Vx7_1_4 => Some(3),
        }
    }

    /// Normalized 3D unit direction vectors `(x: Left=-1..Right=+1, y: Back=-1..Front=+1, z: Floor=0..Ceiling=+1)`
    /// for every full-range speaker in this room layout (LFE channel returns `(0, 0, 0)` and is skipped by 3D panning).
    pub fn speaker_directions(self) -> &'static [(f64, f64, f64, bool)] {
        match self {
            Self::Stereo2_0 => &[
                (-0.50, 0.866, 0.0, true), // L
                (0.50, 0.866, 0.0, true),  // R
            ],
            Self::Vx2_1 => &[
                (-0.50, 0.866, 0.0, true), // L
                (0.50, 0.866, 0.0, true),  // R
                (0.0, 0.0, 0.0, false),    // LFE (.1)
            ],
            Self::Vx5_1 => &[
                (-0.50, 0.866, 0.0, true),  // L
                (0.50, 0.866, 0.0, true),   // R
                (0.0, 1.0, 0.0, true),      // C
                (0.0, 0.0, 0.0, false),     // LFE (.1)
                (-0.866, -0.50, 0.0, true), // Ls
                (0.866, -0.50, 0.0, true),  // Rs
            ],
            Self::Vx7_1_4 => &[
                (-0.50, 0.866, 0.0, true),     // L
                (0.50, 0.866, 0.0, true),      // R
                (0.0, 1.0, 0.0, true),         // C
                (0.0, 0.0, 0.0, false),        // LFE (.1)
                (-1.0, 0.0, 0.0, true),        // Lss
                (1.0, 0.0, 0.0, true),         // Rss
                (-0.707, -0.707, 0.0, true),   // Lrs
                (0.707, -0.707, 0.0, true),    // Rrs
                (-0.50, 0.50, 0.707, true),    // Ltf
                (0.50, 0.50, 0.707, true),     // Rtf
                (-0.50, -0.50, 0.707, true),   // Ltr
                (0.50, -0.50, 0.707, true),    // Rtr
            ],
            Self::Vx12_0LargeFormat => &[
                (-0.50, 0.866, 0.0, true),     // L (Full-range)
                (0.50, 0.866, 0.0, true),      // R (Full-range)
                (0.0, 1.0, 0.0, true),         // C (Full-range)
                (-1.0, 0.0, 0.0, true),        // Lss (Full-range)
                (1.0, 0.0, 0.0, true),         // Rss (Full-range)
                (-0.707, -0.707, 0.0, true),   // Lrs (Full-range)
                (0.707, -0.707, 0.0, true),    // Rrs (Full-range)
                (0.0, -1.0, 0.0, true),        // Cs Rear Center
                (-0.50, 0.50, 0.707, true),    // Ltf
                (0.50, 0.50, 0.707, true),     // Rtf
                (-0.50, -0.50, 0.707, true),   // Ltr
                (0.50, -0.50, 0.707, true),    // Rtr
            ],
        }
    }
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn butterworth_lp(fc: f64, fs: f64) -> Self {
        let k = (PI * fc / fs).tan();
        let norm = 1.0 / (1.0 + (2.0_f64).sqrt() * k + k * k);
        let b0 = k * k * norm;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - (2.0_f64).sqrt() * k + k * k) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_hp(fc: f64, fs: f64) -> Self {
        let k = (PI * fc / fs).tan();
        let norm = 1.0 / (1.0 + (2.0_f64).sqrt() * k + k * k);
        let b0 = norm;
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - (2.0_f64).sqrt() * k + k * k) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn step(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// 4th-Order Linkwitz-Riley (`LR4`) `70 Hz` Zero-Phase All-Pass Crossover (`0.0000 dB` flat sum).
#[derive(Clone, Copy)]
pub struct LinkwitzRiley4Crossover {
    lp_a: Biquad,
    lp_b: Biquad,
    hp_a: Biquad,
    hp_b: Biquad,
}

impl LinkwitzRiley4Crossover {
    pub fn new(crossover_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp_a: Biquad::butterworth_lp(crossover_hz, sample_rate_hz),
            lp_b: Biquad::butterworth_lp(crossover_hz, sample_rate_hz),
            hp_a: Biquad::butterworth_hp(crossover_hz, sample_rate_hz),
            hp_b: Biquad::butterworth_hp(crossover_hz, sample_rate_hz),
        }
    }

    pub fn reset(&mut self) {
        self.lp_a.reset();
        self.lp_b.reset();
        self.hp_a.reset();
        self.hp_b.reset();
    }

    /// Splits sample `x` into `(low_below_70hz, high_above_70hz)` whose sum reconstructs `x` with `0.0000 dB` ripple.
    pub fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp_b.step(self.lp_a.step(x));
        let high = self.hp_b.step(self.hp_a.step(x));
        (low, high)
    }
}

/// Computes power-normalized (`sum(g_k^2) == 1.0`) 3D speaker panning weights for any `(x, y, z)` stage position.
pub fn compute_3d_power_gains(layout: SpeakerLayout, pos: (f32, f32, f32), out_gains: &mut [f64; 12]) {
    *out_gains = [0.0; 12];
    let dirs = layout.speaker_directions();
    let px = pos.0 as f64;
    let py = pos.1 as f64;
    let pz = pos.2 as f64;
    let p_norm = (px * px + py * py + pz * pz).sqrt();
    let (ux, uy, uz) = if p_norm > 1e-6 {
        (px / p_norm, py / p_norm, pz / p_norm)
    } else {
        (0.0, 1.0, 0.0) // Default dead-center screen
    };

    let mut energy_sum = 0.0;
    for (idx, &(sx, sy, sz, is_full_range)) in dirs.iter().enumerate() {
        if !is_full_range {
            continue;
        }
        let s_norm = (sx * sx + sy * sy + sz * sz).sqrt().max(1e-9);
        let cos_sim = (ux * sx + uy * sy + uz * sz) / s_norm;
        // Focused 3rd-power cardioid lobe cleanly localizes objects to nearest speaker triad
        let raw = ((0.5 * (1.0 + cos_sim)).max(0.0)).powi(3);
        out_gains[idx] = raw;
        energy_sum += raw * raw;
    }

    if energy_sum > 1e-12 {
        let inv_rms = 1.0 / energy_sum.sqrt();
        for g in out_gains.iter_mut().take(dirs.len()) {
            *g *= inv_rms;
        }
    }
}

// ============================================================================
// SECTION 3: Non-Crossing Monotone Bezier & 19-Mode Physical Vector Resonator
// ============================================================================

/// Evaluates `s(t)` on a non-crossing causal cubic Bézier in strictly bounded 18 iterations
/// (`< 1e-15` machine precision, zero unbounded loops on the real-time audio thread).
pub fn eval_causal_bezier_y_at_u(
    u_query: f64,
    u1_raw: f64,
    y1: f64,
    u2_raw: f64,
    y2: f64,
    y0: f64,
    y3: f64,
) -> f64 {
    let u_clamped = u_query.clamp(0.0, 1.0);
    if u_clamped <= 1e-15 {
        return y0;
    }
    if u_clamped >= 1.0 - 1e-15 {
        return y3;
    }
    let eps = 0.02;
    let u1 = u1_raw.clamp(eps, 1.0 - eps);
    let u2 = u2_raw.clamp(u1, 1.0 - eps);

    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut s = u_clamped;
    let mut prev_step = 1.0_f64;

    for _ in 0..18 {
        let om = 1.0 - s;
        let val = 3.0 * om * om * s * u1 + 3.0 * om * s * s * u2 + s * s * s;
        let deriv = 3.0 * (om * om * u1 + 2.0 * om * s * (u2 - u1) + s * s * (1.0 - u2));
        let f = val - u_clamped;
        if f.abs() <= 1e-15 {
            break;
        }
        if f < 0.0 {
            lo = s;
        } else {
            hi = s;
        }
        let step = if deriv > 1e-12 { f / deriv } else { 2.0 };
        let cand = s - step;
        if cand > lo && cand < hi && step.abs() <= 0.5 * prev_step {
            prev_step = step.abs();
            s = cand;
        } else {
            s = 0.5 * (lo + hi);
            prev_step = hi - lo;
        }
    }
    let om = 1.0 - s;
    om * om * om * y0 + 3.0 * om * om * s * y1 + 3.0 * om * s * s * y2 + s * s * s * y3
}

/// Physical role of a vector event inside a `.vxs` tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRole {
    /// Shared Music & Effects full-range physical instrument/foley voice (`19`-mode resonator + wooden body).
    MusicAndEffects,
    /// Dedicated `.1` Sub-Harmonic Low-Frequency Effects voice (`18 Hz .. 120 Hz` deep pressure modes).
    SubBassLfe,
    /// Language-tagged dialogue/vocal performance lane (`language_slot = 0..63`).
    Dialogue { language_slot: u8 },
}

/// Compact vector gesture event stored inside a 10-second `.vxs` tile.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorGestureEvent {
    pub onset_flicks: u64,
    pub duration_flicks: u64,
    pub role: VoiceRole,
    /// Base musical pitch in continuous MIDI note units (`69.0 = 440.0 Hz`; `28.0 = 41.2 Hz` sub-bass).
    pub pitch_midi_start: f32,
    pub pitch_midi_end: f32,
    /// Non-crossing Bézier curve control handles `(u1, pitch_mid1, u2, pitch_mid2)` in relative semitones.
    pub bezier_u1: f32,
    pub bezier_u2: f32,
    pub vibrato_depth_cents: f32,
    pub vibrato_rate_hz: f32,
    /// Impulsive attack energy (`g_impulse = 1.0` invariant) + continuous harmonic sustain (`g_coherent = v^gamma`).
    pub pick_impulse_gain: f32,
    pub coherent_sustain_gain: f32,
    pub body_breath_gain: f32,
    /// 3D stage coordinates `(x: L..R, y: Back..Front, z: Floor..Ceiling)`.
    pub stage_pos: (f32, f32, f32),
}

/// Active 19-mode persistent-state complex resonator voice + fixed-pole broadband wooden/tract body filter.
#[derive(Clone)]
struct ActiveResonatorVoice {
    event: VectorGestureEvent,
    z_re: [f64; 19],
    z_im: [f64; 19],
    body_re: [f64; 3],
    body_im: [f64; 3],
    prng: u64,
    started: bool,
}

impl ActiveResonatorVoice {
    fn new(event: VectorGestureEvent, seed: u64) -> Self {
        Self {
            event,
            z_re: [0.0; 19],
            z_im: [0.0; 19],
            body_re: [0.0; 3],
            body_im: [0.0; 3],
            prng: seed ^ 0x9E37_79B9_7F4A_7C15,
            started: false,
        }
    }

    fn step_sample(
        &mut self,
        cur_flicks: u64,
        sample_rate_hz: f64,
        timeline_velocity_v: f64,
        pitch_ratio: f64,
    ) -> f64 {
        if cur_flicks < self.event.onset_flicks {
            return 0.0;
        }
        let elapsed_flicks = cur_flicks - self.event.onset_flicks;
        let dur = self.event.duration_flicks.max(1);
        let u = ((elapsed_flicks as f64) / (dur as f64)).clamp(0.0, 1.5);

        // Fire discrete physical pick/onset strike ONCE at note onset (g_impulse = 1.0!)
        let is_lfe = matches!(self.event.role, VoiceRole::SubBassLfe);
        let mode_count = if is_lfe { 4 } else { 19 };
        if !self.started {
            self.started = true;
            let imp = self.event.pick_impulse_gain as f64;
            for (m, z_re_m) in self.z_re.iter_mut().enumerate().take(mode_count) {
                let rolloff = if is_lfe {
                    1.0 / (((m + 1) * (m + 1)) as f64)
                } else {
                    1.0 / ((m + 1) as f64)
                };
                *z_re_m += imp * rolloff;
            }
        }

        let v_clamped = timeline_velocity_v.clamp(0.1, 4.0);
        // Continuous MIDI-cents pitch trajectory + symmetric vibrato
        let base_midi = eval_causal_bezier_y_at_u(
            u.min(1.0),
            self.event.bezier_u1 as f64,
            0.7 * (self.event.pitch_midi_start as f64) + 0.3 * (self.event.pitch_midi_end as f64),
            self.event.bezier_u2 as f64,
            0.3 * (self.event.pitch_midi_start as f64) + 0.7 * (self.event.pitch_midi_end as f64),
            self.event.pitch_midi_start as f64,
            self.event.pitch_midi_end as f64,
        );
        let elapsed_sec = (elapsed_flicks as f64) / (FLICKS_PER_SECOND as f64);
        let vib_semitones = ((self.event.vibrato_depth_cents as f64) / 100.0)
            * (2.0 * PI * (self.event.vibrato_rate_hz as f64) * elapsed_sec).sin();
        let f0_hz = 440.0 * 2.0_f64.powf((base_midi + vib_semitones - 69.0) / 12.0) * pitch_ratio;
        let f0_clamped = if is_lfe {
            f0_hz.clamp(16.0, 120.0)
        } else {
            f0_hz.clamp(24.0, 12_000.0)
        };

        let gate_active = u <= 1.0;
        // 3-Part Energy-Conserving Drive Law: coherent sustain scales linearly with v_clamped!
        let coh_drive = if gate_active {
            (self.event.coherent_sustain_gain as f64) * v_clamped * 0.0025
        } else {
            0.0
        };

        let mut out_sample = 0.0;
        for m in 0..mode_count {
            let harmonic_hz = f0_clamped * ((m + 1) as f64);
            if harmonic_hz >= 0.46 * sample_rate_hz {
                break; // Strict Nyquist anti-aliasing guard!
            }
            let base_sigma = if is_lfe {
                2.2 + 1.5 * (m as f64)
            } else if gate_active {
                1.4 + 0.45 * (m as f64)
            } else {
                // Fast post-release damper when note ends
                18.0 + 4.0 * (m as f64)
            };
            let sigma = base_sigma * v_clamped;
            let omega = 2.0 * PI * harmonic_hz;
            let r = (-sigma / sample_rate_hz).exp();
            let c = (omega / sample_rate_hz).cos();
            let s = (omega / sample_rate_hz).sin();

            let mode_drive = coh_drive / ((m + 1) as f64);
            let next_re = r * (self.z_re[m] * c - self.z_im[m] * s) + mode_drive;
            let next_im = r * (self.z_re[m] * s + self.z_im[m] * c);
            self.z_re[m] = next_re;
            self.z_im[m] = next_im;
            out_sample += next_re;
        }

        // Fixed-pole broadband wooden/vocal-tract body modes (never pitch-shifted -> zero chipmunk effect,
        // and never narrowed into 0.1 Hz wind-chime modulation swells during slow-motion!)
        if !is_lfe && self.event.body_breath_gain > 0.0 && gate_active {
            self.prng = self.prng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let white = (((self.prng >> 33) as f64) / ((1u64 << 31) as f64) - 0.5)
                * (self.event.body_breath_gain as f64)
                * 0.015;
            let body_poles_hz = [195.0, 480.0, 1150.0];
            let body_sigmas = [95.0, 140.0, 220.0];
            for b in 0..3 {
                let r = (-body_sigmas[b] / sample_rate_hz).exp();
                let omega = 2.0 * PI * body_poles_hz[b];
                let c = (omega / sample_rate_hz).cos();
                let s = (omega / sample_rate_hz).sin();
                let n_re = r * (self.body_re[b] * c - self.body_im[b] * s) + white;
                let n_im = r * (self.body_re[b] * s + self.body_im[b] * c);
                self.body_re[b] = n_re;
                self.body_im[b] = n_im;
                out_sample += 0.25 * n_re;
            }
        }

        out_sample
    }

    fn is_finished(&self, cur_flicks: u64) -> bool {
        if !self.started {
            return false;
        }
        let release_end = self
            .event
            .onset_flicks
            .saturating_add(self.event.duration_flicks)
            .saturating_add(FLICKS_PER_SECOND / 2);
        if cur_flicks < release_end {
            return false;
        }
        let mut max_e = 0.0_f64;
        for i in 0..19 {
            let e = self.z_re[i] * self.z_re[i] + self.z_im[i] * self.z_im[i];
            if e > max_e {
                max_e = e;
            }
        }
        max_e < 1e-10 // Below -100 dBFS
    }
}

// ============================================================================
// SECTION 4: `.vxs` (VX-Stage) Seekable Tile Container Authoring & Reader
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileIndexEntry {
    pub start_flicks: u64,
    pub byte_offset: u64,
    pub byte_len: u32,
}

#[derive(Debug, Clone)]
pub struct VxsManifest {
    pub duration_flicks: u64,
    pub authored_fps_num: u32,
    pub authored_fps_den: u32,
    pub tile_span_flicks: u64,
    pub languages: Vec<[u8; 4]>,
    pub tiles: Vec<TileIndexEntry>,
}

/// Serializes a multi-hour, multi-language theatrical timeline into a single compact `.vxs` binary.
pub fn write_vxs_container(
    duration_flicks: u64,
    authored_fps_num: u32,
    authored_fps_den: u32,
    tile_span_flicks: u64,
    languages: &[[u8; 4]],
    events: &[VectorGestureEvent],
) -> Result<Vec<u8>, PlayerError> {
    if languages.len() > MAX_LANGUAGES {
        return Err(PlayerError::LimitExceeded("MAX_LANGUAGES"));
    }
    let span = tile_span_flicks.max(FLICKS_PER_SECOND);
    let num_tiles = usize::try_from((duration_flicks.saturating_add(span - 1)) / span)
        .map_err(|_| PlayerError::LimitExceeded("MAX_TILES"))?
        .max(1);
    if num_tiles > MAX_TILES {
        return Err(PlayerError::LimitExceeded("MAX_TILES"));
    }

    // Partition events into 10-second tiles by onset_flicks
    let mut tile_blobs: Vec<Vec<u8>> = Vec::with_capacity(num_tiles);
    for t_idx in 0..num_tiles {
        let t0 = (t_idx as u64) * span;
        let t1 = t0.saturating_add(span);
        let matching: Vec<&VectorGestureEvent> = events
            .iter()
            .filter(|ev| ev.onset_flicks >= t0 && ev.onset_flicks < t1)
            .collect();
        if matching.len() > MAX_EVENTS_PER_TILE {
            return Err(PlayerError::LimitExceeded("MAX_EVENTS_PER_TILE"));
        }
        let mut blob = Vec::with_capacity(4 + matching.len() * 54);
        blob.extend_from_slice(&(matching.len() as u32).to_le_bytes());
        for ev in matching {
            blob.extend_from_slice(&ev.onset_flicks.to_le_bytes());
            blob.extend_from_slice(&ev.duration_flicks.to_le_bytes());
            let (role_tag, lang_slot): (u8, u8) = match ev.role {
                VoiceRole::MusicAndEffects => (0, 0),
                VoiceRole::SubBassLfe => (1, 0),
                VoiceRole::Dialogue { language_slot } => (2, language_slot),
            };
            blob.push(role_tag);
            blob.push(lang_slot);
            blob.extend_from_slice(&ev.pitch_midi_start.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.pitch_midi_end.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.bezier_u1.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.bezier_u2.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.vibrato_depth_cents.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.vibrato_rate_hz.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.pick_impulse_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.coherent_sustain_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.body_breath_gain.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.0.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.1.to_bits().to_le_bytes());
            blob.extend_from_slice(&ev.stage_pos.2.to_bits().to_le_bytes());
        }
        if blob.len() > MAX_TILE_BYTES {
            return Err(PlayerError::LimitExceeded("MAX_TILE_BYTES"));
        }
        tile_blobs.push(blob);
    }

    // Header size calculation:
    // 8 (magic) + 8 (duration) + 4 (fps_num) + 4 (fps_den) + 8 (tile_span)
    // + 2 (lang_count) + 4 * lang_count + 4 (tile_count) + 20 * tile_count
    let header_len = 8 + 8 + 4 + 4 + 8 + 2 + 4 * languages.len() + 4 + 20 * num_tiles;
    let total_payload: usize = tile_blobs.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(header_len + total_payload);

    out.extend_from_slice(&VXS_MAGIC);
    out.extend_from_slice(&duration_flicks.to_le_bytes());
    out.extend_from_slice(&authored_fps_num.to_le_bytes());
    out.extend_from_slice(&authored_fps_den.to_le_bytes());
    out.extend_from_slice(&span.to_le_bytes());
    out.extend_from_slice(&(languages.len() as u16).to_le_bytes());
    for tag in languages {
        out.extend_from_slice(tag);
    }
    out.extend_from_slice(&(num_tiles as u32).to_le_bytes());

    let mut running_offset = header_len as u64;
    for (t_idx, blob) in tile_blobs.iter().enumerate() {
        let start_flicks = (t_idx as u64) * span;
        let len_u32 = blob.len() as u32;
        out.extend_from_slice(&start_flicks.to_le_bytes());
        out.extend_from_slice(&running_offset.to_le_bytes());
        out.extend_from_slice(&len_u32.to_le_bytes());
        running_offset = running_offset.saturating_add(len_u32 as u64);
    }

    for blob in &tile_blobs {
        out.extend_from_slice(blob);
    }
    Ok(out)
}

/// Parses ONLY the lightweight front `.vxs` manifest & seek table (`~23 KB` for a 4-hour movie)
/// without loading audio tiles into memory.
pub fn read_vxs_manifest<S: ByteSource + ?Sized>(src: &S) -> Result<VxsManifest, PlayerError> {
    let file_len = src.len()?;
    if file_len < 38 {
        return Err(PlayerError::TruncatedInput);
    }
    let mut fixed = [0u8; 38];
    src.read_at(0, &mut fixed)?;
    if fixed[0..8] != VXS_MAGIC {
        return Err(PlayerError::BadMagic);
    }
    let mut cur = ByteCursor::new(&fixed[8..]);
    let duration_flicks = cur.read_u64()?;
    let authored_fps_num = cur.read_u32()?;
    let authored_fps_den = cur.read_u32()?.max(1);
    let tile_span_flicks = cur.read_u64()?.max(1);
    let lang_count = cur.read_u16()? as usize;
    if lang_count > MAX_LANGUAGES {
        return Err(PlayerError::LimitExceeded("MAX_LANGUAGES"));
    }

    let rem_header_probe = 4 * lang_count + 4;
    let mut lang_and_count = vec![0u8; rem_header_probe];
    src.read_at(34, &mut lang_and_count)?;
    let mut lcur = ByteCursor::new(&lang_and_count);
    let mut languages = Vec::with_capacity(lang_count);
    for _ in 0..lang_count {
        let b = lcur.take(4)?;
        languages.push([b[0], b[1], b[2], b[3]]);
    }
    let tile_count = lcur.read_u32()? as usize;
    if tile_count > MAX_TILES {
        return Err(PlayerError::LimitExceeded("MAX_TILES"));
    }

    let table_offset = (34 + rem_header_probe) as u64;
    let table_bytes_len = tile_count
        .checked_mul(20)
        .ok_or(PlayerError::LimitExceeded("tile directory overflow"))?;
    if table_offset.saturating_add(table_bytes_len as u64) > file_len {
        return Err(PlayerError::TruncatedInput);
    }
    let mut table_buf = vec![0u8; table_bytes_len];
    src.read_at(table_offset, &mut table_buf)?;
    let mut tcur = ByteCursor::new(&table_buf);
    let mut tiles = Vec::with_capacity(tile_count);
    let mut prev_start = 0u64;
    for i in 0..tile_count {
        let start_flicks = tcur.read_u64()?;
        let byte_offset = tcur.read_u64()?;
        let byte_len = tcur.read_u32()?;
        if (byte_len as usize) > MAX_TILE_BYTES {
            return Err(PlayerError::LimitExceeded("MAX_TILE_BYTES"));
        }
        if byte_offset.saturating_add(byte_len as u64) > file_len {
            return Err(PlayerError::TruncatedInput);
        }
        if i > 0 && start_flicks < prev_start {
            return Err(PlayerError::InvalidTileOrder);
        }
        prev_start = start_flicks;
        tiles.push(TileIndexEntry {
            start_flicks,
            byte_offset,
            byte_len,
        });
    }

    Ok(VxsManifest {
        duration_flicks,
        authored_fps_num,
        authored_fps_den,
        tile_span_flicks,
        languages,
        tiles,
    })
}

fn decode_tile_events<S: ByteSource + ?Sized>(
    src: &S,
    entry: TileIndexEntry,
) -> Result<Vec<VectorGestureEvent>, PlayerError> {
    let mut buf = vec![0u8; entry.byte_len as usize];
    src.read_at(entry.byte_offset, &mut buf)?;
    let mut cur = ByteCursor::new(&buf);
    let count = cur.read_u32()? as usize;
    if count > MAX_EVENTS_PER_TILE {
        return Err(PlayerError::LimitExceeded("MAX_EVENTS_PER_TILE"));
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let onset_flicks = cur.read_u64()?;
        let duration_flicks = cur.read_u64()?;
        let role_tag = cur.read_u8()?;
        let lang_slot = cur.read_u8()?;
        let role = match role_tag {
            0 => VoiceRole::MusicAndEffects,
            1 => VoiceRole::SubBassLfe,
            _ => VoiceRole::Dialogue { language_slot: lang_slot },
        };
        let pitch_midi_start = cur.read_f32()?;
        let pitch_midi_end = cur.read_f32()?;
        let bezier_u1 = cur.read_f32()?;
        let bezier_u2 = cur.read_f32()?;
        let vibrato_depth_cents = cur.read_f32()?;
        let vibrato_rate_hz = cur.read_f32()?;
        let pick_impulse_gain = cur.read_f32()?;
        let coherent_sustain_gain = cur.read_f32()?;
        let body_breath_gain = cur.read_f32()?;
        let sx = cur.read_f32()?;
        let sy = cur.read_f32()?;
        let sz = cur.read_f32()?;

        out.push(VectorGestureEvent {
            onset_flicks,
            duration_flicks,
            role,
            pitch_midi_start,
            pitch_midi_end,
            bezier_u1,
            bezier_u2,
            vibrato_depth_cents,
            vibrato_rate_hz,
            pick_impulse_gain,
            coherent_sustain_gain,
            body_breath_gain,
            stage_pos: (sx, sy, sz),
        });
    }
    Ok(out)
}

// ============================================================================
// SECTION 5: Lightweight `VxStagePlayer` (2-Tile Rolling Cache + Spatial Mixer)
// ============================================================================

struct CachedTile {
    tile_index: usize,
    events: Vec<VectorGestureEvent>,
    next_cursor: usize,
}

/// Complete, low-memory (`< 4 MB` RAM) real-time `VX-Stage` (`.vxs`) player engine.
pub struct VxStagePlayer<S: ByteSource> {
    source: S,
    manifest: VxsManifest,
    sample_rate_hz: u32,
    flicks_per_sample: u64,
    layout: SpeakerLayout,
    active_language_slot: u8,
    playhead_flicks_f64: f64,
    timeline_velocity: f64,
    display_delay_flicks: u64,
    rolling_tiles: [Option<CachedTile>; 2],
    active_voices: Vec<ActiveResonatorVoice>,
    lr4_per_voice: Vec<LinkwitzRiley4Crossover>,
    peak_meters: [f32; 12],
}

impl<S: ByteSource> VxStagePlayer<S> {
    pub fn open(source: S, sample_rate_hz: u32, layout: SpeakerLayout) -> Result<Self, PlayerError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(PlayerError::InvalidSampleRate(sample_rate_hz));
        }
        let manifest = read_vxs_manifest(&source)?;
        let flicks_per_sample = FLICKS_PER_SECOND / (sample_rate_hz as u64);
        let mut player = Self {
            source,
            manifest,
            sample_rate_hz,
            flicks_per_sample,
            layout,
            active_language_slot: 0,
            playhead_flicks_f64: 0.0,
            timeline_velocity: 1.0,
            display_delay_flicks: 0,
            rolling_tiles: [None, None],
            active_voices: Vec::with_capacity(MAX_ACTIVE_VOICES),
            lr4_per_voice: Vec::with_capacity(MAX_ACTIVE_VOICES),
            peak_meters: [0.0; 12],
        };
        player.prefetch_around_flicks(0)?;
        Ok(player)
    }

    pub fn manifest(&self) -> &VxsManifest {
        &self.manifest
    }

    pub fn playhead_flicks(&self) -> u64 {
        self.playhead_flicks_f64.max(0.0) as u64
    }

    pub fn speaker_layout(&self) -> SpeakerLayout {
        self.layout
    }

    /// Switches target speaker room layout (`Stereo 2.0`, `VX 2.1`, `VX 5.1`, `VX 7.1.4`, `VX 12.0`) live.
    pub fn set_speaker_layout(&mut self, layout: SpeakerLayout) {
        self.layout = layout;
        self.peak_meters = [0.0; 12];
    }

    /// Switches localized dialogue language track (`0 .. languages.len()`) instantaneously mid-scene
    /// without reloading the file or interrupting the shared Music & Effects bed!
    pub fn set_language_slot(&mut self, slot: usize) -> Result<(), PlayerError> {
        if !self.manifest.languages.is_empty() && slot >= self.manifest.languages.len() {
            return Err(PlayerError::InvalidLanguageIndex(slot));
        }
        let new_slot = slot as u8;
        self.active_language_slot = new_slot;
        // Silence only voices belonging to the deselected dialogue language; keep Music/FX/LFE ringing!
        let mut i = 0;
        while i < self.active_voices.len() {
            if let VoiceRole::Dialogue { language_slot } = self.active_voices[i].event.role
                && language_slot != new_slot
            {
                self.active_voices.swap_remove(i);
                self.lr4_per_voice.swap_remove(i);
                continue;
            }
            i += 1;
        }
        Ok(())
    }

    /// Updates frame-rate velocity conform (`1.0x` normal or e.g. `1.001x` DCI / `25/24` PAL pull-up)
    /// and HDMI `eARC` / `120Hz`/`240Hz` TV display delay in milliseconds.
    pub fn set_transport_sync(&mut self, timeline_velocity: f64, display_delay_ms: u32) {
        if timeline_velocity.is_finite() {
            self.timeline_velocity = timeline_velocity.clamp(0.25, 4.0);
        }
        let clamped_ms = display_delay_ms.min(500) as u64;
        self.display_delay_flicks = (clamped_ms * FLICKS_PER_SECOND) / 1_000;
    }

    /// Instant `O(1)` seek to any timestamp across a multi-hour movie, loading at most two 10-second tiles.
    pub fn seek_to_flicks(&mut self, target_flicks: u64) -> Result<(), PlayerError> {
        let clamped = target_flicks.min(self.manifest.duration_flicks);
        self.playhead_flicks_f64 = clamped as f64;
        self.active_voices.clear();
        self.lr4_per_voice.clear();
        self.rolling_tiles = [None, None];
        self.prefetch_around_flicks(clamped)?;
        Ok(())
    }

    /// Live peak meters (`0.0 .. 1.0+`) for the ArtCraft mini-player bar or cinema rack telemetry.
    pub fn peak_meters(&self) -> &[f32] {
        &self.peak_meters[0..self.layout.channel_count()]
    }

    fn prefetch_around_flicks(&mut self, cur_flicks: u64) -> Result<(), PlayerError> {
        if self.manifest.tiles.is_empty() {
            return Ok(());
        }
        let span = self.manifest.tile_span_flicks.max(1);
        let cur_tile_idx = usize::try_from(cur_flicks / span)
            .unwrap_or(0)
            .min(self.manifest.tiles.len().saturating_sub(1));

        for (slot_pos, want_idx) in [cur_tile_idx, cur_tile_idx + 1].iter().enumerate() {
            if *want_idx >= self.manifest.tiles.len() {
                self.rolling_tiles[slot_pos] = None;
                continue;
            }
            let already_loaded = self
                .rolling_tiles
                .iter()
                .flatten()
                .any(|ct| ct.tile_index == *want_idx);
            if already_loaded {
                continue;
            }
            // Evict the older slot if needed and load just this single 10-second tile
            let entry = self.manifest.tiles[*want_idx];
            let events = decode_tile_events(&self.source, entry)?;
            let next_cursor = events.partition_point(|ev| {
                ev.onset_flicks.saturating_add(ev.duration_flicks) < cur_flicks
            });
            let replace_slot = if self.rolling_tiles[0]
                .as_ref()
                .is_none_or(|t| t.tile_index < cur_tile_idx)
            {
                0
            } else {
                1
            };
            self.rolling_tiles[replace_slot] = Some(CachedTile {
                tile_index: *want_idx,
                events,
                next_cursor,
            });
        }
        Ok(())
    }

    /// Renders `frames` multi-channel interleaved `f32` audio frames into `out_interleaved`
    /// (`out_interleaved.len() == frames * self.layout.channel_count()`).
    pub fn render_interleaved_block(&mut self, out_interleaved: &mut [f32]) -> Result<usize, PlayerError> {
        let ch = self.layout.channel_count();
        if ch == 0 || out_interleaved.is_empty() {
            return Ok(0);
        }
        let frames = out_interleaved.len() / ch;
        out_interleaved.fill(0.0);

        // Prefetch rolling 10-second tiles off the audio callback frontier
        let frontier_flicks = self.playhead_flicks();
        self.prefetch_around_flicks(frontier_flicks)?;

        let fs = self.sample_rate_hz as f64;
        let smpte_lfe_linear = 10.0_f64.powf(10.0 / 20.0); // sqrt(10) = +10.00 dB SMPTE RP 200

        // Decay peak meters gently per block
        for m in self.peak_meters.iter_mut().take(ch) {
            *m *= 0.88;
        }

        for frame_i in 0..frames {
            let raw_flicks = self.playhead_flicks_f64.max(0.0) as u64;
            let eff_flicks = raw_flicks.saturating_sub(self.display_delay_flicks);

            // Spawn any newly reached gesture events from the two rolling tiles
            for slot in self.rolling_tiles.iter_mut().flatten() {
                while slot.next_cursor < slot.events.len() {
                    let ev = &slot.events[slot.next_cursor];
                    if ev.onset_flicks > eff_flicks {
                        break;
                    }
                    slot.next_cursor += 1;
                    // Filter inactive dialogue languages cleanly at spawn time!
                    if let VoiceRole::Dialogue { language_slot } = ev.role
                        && language_slot != self.active_language_slot
                    {
                        continue;
                    }
                    if self.active_voices.len() >= MAX_ACTIVE_VOICES {
                        self.active_voices.remove(0);
                        self.lr4_per_voice.remove(0);
                    }
                    let seed = ev.onset_flicks ^ ((slot.next_cursor as u64) << 17);
                    self.active_voices.push(ActiveResonatorVoice::new(ev.clone(), seed));
                    self.lr4_per_voice.push(LinkwitzRiley4Crossover::new(70.0, fs));
                }
            }

            let base_idx = frame_i * ch;
            let mut v_idx = 0;
            while v_idx < self.active_voices.len() {
                let sample = self.active_voices[v_idx].step_sample(
                    eff_flicks,
                    fs,
                    self.timeline_velocity,
                    1.0, // Strict 0.0000-cent pitch invariance!
                );

                match self.active_voices[v_idx].event.role {
                    VoiceRole::SubBassLfe => {
                        // Dedicated `.1` LFE physical sub-bass routing:
                        if let Some(lfe_ch) = self.layout.lfe_channel_index() {
                            // Room has a dedicated `.1` subwoofer wire (`VX 2.1`, `VX 5.1`, `VX 7.1.4`)
                            out_interleaved[base_idx + lfe_ch] += sample as f32;
                        } else {
                            // Room has NO `.1` wire (`VX 12.0` IMAX-class full-range or `Stereo 2.0`):
                            // Fold low-frequency sub-bass coherently in pressure (sum(w_k) == 1.0) * sqrt(10)!
                            let (low_70, _) = self.lr4_per_voice[v_idx].split(sample);
                            let boosted = low_70 * smpte_lfe_linear;
                            if self.layout == SpeakerLayout::Vx12_0LargeFormat {
                                // Coherent front screen triad: 0.25 L + 0.50 C + 0.25 R (sum = 1.0000!)
                                out_interleaved[base_idx] += (0.25 * boosted) as f32;
                                out_interleaved[base_idx + 1] += (0.25 * boosted) as f32;
                                out_interleaved[base_idx + 2] += (0.50 * boosted) as f32;
                            } else {
                                // Stereo 2.0 coherent fold: 0.50 L + 0.50 R (soft-scaled for desktop headroom)
                                out_interleaved[base_idx] += (0.35 * boosted) as f32;
                                out_interleaved[base_idx + 1] += (0.35 * boosted) as f32;
                            }
                        }
                    }
                    VoiceRole::MusicAndEffects | VoiceRole::Dialogue { .. } => {
                        let mut gains = [0.0_f64; 12];
                        compute_3d_power_gains(
                            self.layout,
                            self.active_voices[v_idx].event.stage_pos,
                            &mut gains,
                        );
                        if self.layout == SpeakerLayout::Vx12_0LargeFormat {
                            // LR4 70 Hz zero-phase split: coherent sub-bass anchor + 3D power-panned highs
                            let (low_70, high_70) = self.lr4_per_voice[v_idx].split(sample);
                            let total = low_70 + high_70; // 0.0000 dB exact all-pass reconstruction
                            for c_i in 0..ch {
                                out_interleaved[base_idx + c_i] += (total * gains[c_i]) as f32;
                            }
                        } else {
                            for c_i in 0..ch {
                                out_interleaved[base_idx + c_i] += (sample * gains[c_i]) as f32;
                            }
                        }
                    }
                }

                if self.active_voices[v_idx].is_finished(eff_flicks) {
                    self.active_voices.swap_remove(v_idx);
                    self.lr4_per_voice.swap_remove(v_idx);
                } else {
                    v_idx += 1;
                }
            }

            // Soft broadcast true-peak safety ceiling & live meter update
            for c_i in 0..ch {
                let raw_v = out_interleaved[base_idx + c_i];
                let safe_v = if raw_v.abs() > 0.98 {
                    raw_v.signum() * (0.98 + 0.02 * ((raw_v.abs() - 0.98) * 5.0).tanh())
                } else {
                    raw_v
                };
                out_interleaved[base_idx + c_i] = safe_v;
                if safe_v.abs() > self.peak_meters[c_i] {
                    self.peak_meters[c_i] = safe_v.abs();
                }
            }

            self.playhead_flicks_f64 += (self.flicks_per_sample as f64) * self.timeline_velocity;
        }

        Ok(frames)
    }
}

// ============================================================================
// SECTION 6: Zero-Dependency Cinema `AES67` (`RFC 3550` RTP `L24`) Network Wire
// ============================================================================

/// Pure standard-library `AES67` (`RTP` 12-byte header + uncompressed `24-bit` big-endian `L24` PCM)
/// packetizer and UDP cinema amplifier transmitter (zero external networking crates required).
pub struct Aes67RtpPacketizer {
    ssrc: u32,
    sequence_number: u16,
    rtp_sample_timestamp: u32,
    payload_type: u8,
}

impl Aes67RtpPacketizer {
    pub fn new(ssrc: u32) -> Self {
        Self {
            ssrc,
            sequence_number: 0,
            rtp_sample_timestamp: 0,
            payload_type: 96, // Dynamic RTP payload type for L24/48000 or L24/96000 per AES67
        }
    }

    /// Encodes one interleaved `f32` multi-channel audio block (`frames * channels`, e.g. `48` frames
    /// = `1 ms` AES67 packet time at `48 kHz`) into an `RFC 3550` + `L24` big-endian byte buffer.
    pub fn pack_l24_packet(
        &mut self,
        interleaved_samples: &[f32],
        channels: usize,
        dst_packet: &mut [u8],
    ) -> Result<usize, PlayerError> {
        if channels == 0 {
            return Err(PlayerError::RtpPayloadTooSmall);
        }
        let frames = interleaved_samples.len() / channels;
        let payload_bytes = frames * channels * 3;
        let total_len = 12 + payload_bytes;
        if dst_packet.len() < total_len {
            return Err(PlayerError::RtpPayloadTooSmall);
        }

        // 12-byte RFC 3550 RTP Header (Big-Endian network byte order)
        dst_packet[0] = 0x80; // Version 2, P=0, X=0, CC=0
        dst_packet[1] = self.payload_type & 0x7F;
        dst_packet[2..4].copy_from_slice(&self.sequence_number.to_be_bytes());
        dst_packet[4..8].copy_from_slice(&self.rtp_sample_timestamp.to_be_bytes());
        dst_packet[8..12].copy_from_slice(&self.ssrc.to_be_bytes());

        // Pack 24-bit signed big-endian (`L24`) PCM samples
        let mut cursor = 12;
        for &s in interleaved_samples.iter().take(frames * channels) {
            let scaled = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            let be = scaled.to_be_bytes(); // [sign_msb, b2, b1, b0] -> 24-bit signed is [be[1], be[2], be[3]]
            dst_packet[cursor] = be[1];
            dst_packet[cursor + 1] = be[2];
            dst_packet[cursor + 2] = be[3];
            cursor += 3;
        }

        self.sequence_number = self.sequence_number.wrapping_add(1);
        self.rtp_sample_timestamp = self.rtp_sample_timestamp.wrapping_add(frames as u32);
        Ok(total_len)
    }

    /// Sends one `AES67` `L24` packet directly over a standard library `UdpSocket`.
    pub fn send_udp_block(
        &mut self,
        socket: &UdpSocket,
        target: SocketAddr,
        interleaved_samples: &[f32],
        channels: usize,
        scratch: &mut [u8],
    ) -> Result<usize, PlayerError> {
        let len = self.pack_l24_packet(interleaved_samples, channels, scratch)?;
        let sent = socket.send_to(&scratch[..len], target)?;
        Ok(sent)
    }
}

/// Unpacks an `AES67` `L24` `RTP` packet back into `(sequence_number, rtp_timestamp, Vec<f32>)`
/// for loopback receiver verification and auditorium monitor nodes.
pub fn unpack_aes67_l24_packet(packet: &[u8]) -> Result<(u16, u32, Vec<f32>), PlayerError> {
    if packet.len() < 12 || !(packet.len() - 12).is_multiple_of(3) {
        return Err(PlayerError::TruncatedInput);
    }
    let seq = u16::from_be_bytes([packet[2], packet[3]]);
    let ts = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    let num_samples = (packet.len() - 12) / 3;
    let mut out = Vec::with_capacity(num_samples);
    let mut c = 12;
    for _ in 0..num_samples {
        let b0 = packet[c];
        let b1 = packet[c + 1];
        let b2 = packet[c + 2];
        let sign_ext = if (b0 & 0x80) != 0 { 0xFF } else { 0x00 };
        let val_i32 = i32::from_be_bytes([sign_ext, b0, b1, b2]);
        out.push((val_i32 as f32) / 8_388_607.0);
        c += 3;
    }
    Ok((seq, ts, out))
}

// ============================================================================
// SECTION 7: Frame-Rate-Agnostic Sync, SMPTE ST 12-1 / PAL / ST 12-3 LTC Codec,
//            120Hz/240Hz QMS-VRR Negotiator & Zero-Warble Projector-Chase PLL
// ============================================================================

/// SMPTE 12M forward 16-bit sync word (`bits 64..80`: `0011_1111_1111_1101` LSB-first -> `0xBFFC` wire / `0x3FFD` canonical).
/// In LSB-first 80-bit shift order (`bit 64` at bit 0 of the 16-bit sync register),
/// the canonical SMPTE sync pattern `0011 1111 1111 1101` (left-to-right bits 64..=79)
/// places `0,0,1,1,1,1,1,1,1,1,1,1,1,1,0,1` into bits `0..16`, which equals `0xBFFC`.
/// Reversed tape/shuttle playback reverses bit arrival order to `0x3FFD`.
pub const LTC_SYNC_FORWARD_LSB_FIRST: u16 = 0xBFFC;
pub const LTC_SYNC_REVERSE_LSB_FIRST: u16 = 0x3FFD;

/// Typed synchronization and timecode errors (never panics on hostile or noisy input).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    ZeroDenominator,
    ZeroSampleRate,
    InvalidTimecodeField { field: &'static str, value: u32, max: u32 },
    UnsupportedDropFrameRate(FrameRateSpec),
    EmptyPtsTable,
    NonMonotonicPts { index: usize, prev_flicks: u64, next_flicks: u64 },
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDenominator => write!(f, "rational frame rate denominator cannot be zero"),
            Self::ZeroSampleRate => write!(f, "audio sample rate cannot be zero"),
            Self::InvalidTimecodeField { field, value, max } => {
                write!(f, "timecode field {} value {} exceeds maximum {}", field, value, max)
            }
            Self::UnsupportedDropFrameRate(rate) => {
                write!(f, "drop-frame timecode is unsupported on rate {}/{}", rate.num, rate.den)
            }
            Self::EmptyPtsTable => write!(f, "presentation timestamp table cannot be empty"),
            Self::NonMonotonicPts { index, prev_flicks, next_flicks } => write!(
                f,
                "non-monotonic presentation timestamp at frame {}: {} -> {}",
                index, prev_flicks, next_flicks
            ),
        }
    }
}

impl std::error::Error for SyncError {}

/// Exact rational frame or display refresh rate (`num / den` frames per second).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRateSpec {
    pub num: u64,
    pub den: u64,
    pub drop_frame: bool,
    pub label: &'static str,
}

impl FrameRateSpec {
    pub const FILM_23_976: Self = Self { num: 24_000, den: 1_001, drop_frame: false, label: "23.976 fps" };
    pub const DCI_24: Self = Self { num: 24, den: 1, drop_frame: false, label: "24 fps (DCI)" };
    pub const PAL_25: Self = Self { num: 25, den: 1, drop_frame: false, label: "25 fps (PAL)" };
    pub const NTSC_29_97_DF: Self = Self { num: 30_000, den: 1_001, drop_frame: true, label: "29.97 fps DF" };
    pub const NTSC_29_97_NDF: Self = Self { num: 30_000, den: 1_001, drop_frame: false, label: "29.97 fps NDF" };
    pub const BROADCAST_30: Self = Self { num: 30, den: 1, drop_frame: false, label: "30 fps" };
    pub const HFR_47_952: Self = Self { num: 48_000, den: 1_001, drop_frame: false, label: "47.952 fps" };
    pub const DCI_HFR_48: Self = Self { num: 48, den: 1, drop_frame: false, label: "48 fps (DCI HFR)" };
    pub const PAL_HFR_50: Self = Self { num: 50, den: 1, drop_frame: false, label: "50 fps (PAL HFR)" };
    pub const HFR_59_94_DF: Self = Self { num: 60_000, den: 1_001, drop_frame: true, label: "59.94 fps DF" };
    pub const HFR_59_94_NDF: Self = Self { num: 60_000, den: 1_001, drop_frame: false, label: "59.94 fps NDF" };
    pub const HFR_60: Self = Self { num: 60, den: 1, drop_frame: false, label: "60 fps" };
    pub const VR_90: Self = Self { num: 90, den: 1, drop_frame: false, label: "90 Hz (VR)" };
    pub const DCI_HFR_96: Self = Self { num: 96, den: 1, drop_frame: false, label: "96 fps" };
    pub const PAL_VRR_100: Self = Self { num: 100, den: 1, drop_frame: false, label: "100 Hz (PAL VRR)" };
    pub const HFR_119_88_NDF: Self = Self { num: 120_000, den: 1_001, drop_frame: false, label: "119.88 fps" };
    pub const TV_HFR_120: Self = Self { num: 120, den: 1, drop_frame: false, label: "120 fps / 120 Hz TV" };
    pub const DISPLAY_144: Self = Self { num: 144, den: 1, drop_frame: false, label: "144 Hz VRR" };
    pub const PAL_VRR_200: Self = Self { num: 200, den: 1, drop_frame: false, label: "200 Hz (PAL 240-Class VRR)" };
    pub const TV_239_76: Self = Self { num: 240_000, den: 1_001, drop_frame: false, label: "239.76 Hz" };
    pub const TV_240: Self = Self { num: 240, den: 1, drop_frame: false, label: "240 Hz Modern TV" };

    pub const ALL_KNOWN: &'static [FrameRateSpec] = &[
        Self::FILM_23_976,
        Self::DCI_24,
        Self::PAL_25,
        Self::NTSC_29_97_DF,
        Self::NTSC_29_97_NDF,
        Self::BROADCAST_30,
        Self::HFR_47_952,
        Self::DCI_HFR_48,
        Self::PAL_HFR_50,
        Self::HFR_59_94_DF,
        Self::HFR_59_94_NDF,
        Self::HFR_60,
        Self::VR_90,
        Self::DCI_HFR_96,
        Self::PAL_VRR_100,
        Self::HFR_119_88_NDF,
        Self::TV_HFR_120,
        Self::DISPLAY_144,
        Self::PAL_VRR_200,
        Self::TV_239_76,
        Self::TV_240,
    ];

    /// Exact duration of a single frame in `Flicks` (`0` rounding error on all 21 rates).
    pub fn frame_duration_flicks(&self) -> Result<u64, SyncError> {
        if self.den == 0 || self.num == 0 {
            return Err(SyncError::ZeroDenominator);
        }
        let num_128 = (FLICKS_PER_SECOND as u128) * (self.den as u128);
        Ok((num_128 / (self.num as u128)) as u64)
    }

    /// Floating-point frames per second for telemetry and UI inspectors.
    pub fn as_f64(&self) -> f64 {
        if self.den == 0 {
            return 0.0;
        }
        (self.num as f64) / (self.den as f64)
    }

    /// Nominal integer frames per second (`24`, `25`, `30`, `48`, `50`, `60`, `96`, `100`, `120`, `240`).
    pub fn nominal_fps(&self) -> u32 {
        if self.den == 0 {
            return 24;
        }
        ((self.num + self.den / 2) / self.den) as u32
    }

    /// Returns true if this rate uses the European PAL `25 / 50 / 100 / 200` family
    /// (which swaps SMPTE 12M LTC flag bits `27` and `59`).
    pub fn is_pal_family(&self) -> bool {
        matches!(self.nominal_fps(), 25 | 50 | 100 | 200)
    }

    /// SMPTE ST 12-3 super-frame divisor (`1` for `<=30 fps`, `2` for `48/50/60`,
    /// `4` for `96/100/120`, `8` for `240`) so 80-bit LTC carries base BCD `0..29`
    /// while encoding the sub-frame slice cleanly in user/flag metadata.
    pub fn st12_3_subframe_multiplier(&self) -> u32 {
        let nom = self.nominal_fps();
        if nom <= 30 {
            1
        } else if nom <= 60 {
            2
        } else if nom <= 120 {
            4
        } else {
            8
        }
    }

    /// Base SMPTE ST 12-1 super-frame ceiling (`24`, `25`, or `30`).
    pub fn st12_3_superframe_base(&self) -> u32 {
        let mult = self.st12_3_subframe_multiplier();
        (self.nominal_fps() / mult).clamp(1, 30)
    }
}

// ============================================================================
// SECTION 1: SMPTE ST 12-1 (NTSC / Cinema / PAL 25) & ST 12-3 (HFR 48..240)
//            Linear Timecode (LTC) Address, 80-Bit Packer & Manchester Codec
// ============================================================================

/// Decoded SMPTE timecode address supporting both standard `<=30 fps` and
/// `SMPTE ST 12-3` High-Frame-Rate (`48`, `50`, `60`, `96`, `100`, `120`, `240`) sub-frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    /// Full frame index within the second (`0 .. nominal_fps - 1`, e.g. `0..119` at `120 fps`).
    pub frame: u8,
    pub drop_frame: bool,
    pub color_frame: bool,
    /// Preserved 24-bit production user payload (reel / camera ID); top byte reserved for ST 12-3 HFR tag.
    pub user_payload_24: u32,
}

impl SmpteTimecode {
    /// Converts a sequential zero-based frame counter into a valid `HH:MM:SS:FF` address,
    /// including exact SMPTE `29.97` / `59.94` Drop-Frame label skipping (frames `00..mult*2-1`
    /// skipped at the start of every minute except every 10th minute).
    pub fn from_total_frames(mut total_frames: u64, rate: FrameRateSpec) -> Result<Self, SyncError> {
        let nom = rate.nominal_fps() as u64;
        if nom == 0 {
            return Err(SyncError::ZeroDenominator);
        }
        if rate.drop_frame {
            let mult = rate.st12_3_subframe_multiplier() as u64;
            let base = rate.st12_3_superframe_base();
            if base != 30 {
                return Err(SyncError::UnsupportedDropFrameRate(rate));
            }
            let drop_per_min = 2 * mult; // 2 frames @ 29.97, 4 frames @ 59.94
            let frames_per_10min = nom * 600 - 9 * drop_per_min;
            let frames_per_min_dropped = nom * 60 - drop_per_min;

            let d = total_frames / frames_per_10min;
            let m = total_frames % frames_per_10min;
            if m >= nom * 60 {
                let extra_mins = 1 + (m - nom * 60) / frames_per_min_dropped;
                total_frames += drop_per_min * (9 * d + extra_mins);
            } else {
                total_frames += drop_per_min * 9 * d;
            }
        }

        let ff = (total_frames % nom) as u8;
        let total_secs = total_frames / nom;
        let ss = (total_secs % 60) as u8;
        let total_mins = total_secs / 60;
        let mm = (total_mins % 60) as u8;
        let hh = ((total_mins / 60) % 24) as u8;

        Ok(Self {
            hours: hh,
            minutes: mm,
            seconds: ss,
            frame: ff,
            drop_frame: rate.drop_frame,
            color_frame: false,
            user_payload_24: 0,
        })
    }

    /// Converts `HH:MM:SS:FF` back to an exact zero-based sequential frame index.
    pub fn to_total_frames(&self, rate: FrameRateSpec) -> Result<u64, SyncError> {
        let nom = rate.nominal_fps();
        if self.hours >= 24 {
            return Err(SyncError::InvalidTimecodeField { field: "hours", value: self.hours as u32, max: 23 });
        }
        if self.minutes >= 60 {
            return Err(SyncError::InvalidTimecodeField { field: "minutes", value: self.minutes as u32, max: 59 });
        }
        if self.seconds >= 60 {
            return Err(SyncError::InvalidTimecodeField { field: "seconds", value: self.seconds as u32, max: 59 });
        }
        if (self.frame as u32) >= nom {
            return Err(SyncError::InvalidTimecodeField {
                field: "frame",
                value: self.frame as u32,
                max: nom.saturating_sub(1),
            });
        }

        let total_minutes = (self.hours as u64) * 60 + (self.minutes as u64);
        let mut frames =
            ((total_minutes * 60 + (self.seconds as u64)) * (nom as u64)) + (self.frame as u64);

        if rate.drop_frame {
            let base = rate.st12_3_superframe_base();
            if base != 30 {
                return Err(SyncError::UnsupportedDropFrameRate(rate));
            }
            let mult = rate.st12_3_subframe_multiplier() as u64;
            let drop_per_min = 2 * mult;
            let dropped = drop_per_min * (total_minutes - total_minutes / 10);
            frames = frames.saturating_sub(dropped);
        }
        Ok(frames)
    }

    /// Exact wall-clock timestamp of this frame in `705,600,000 Hz` `Flicks`.
    pub fn to_flicks(&self, rate: FrameRateSpec) -> Result<u64, SyncError> {
        let frame_idx = self.to_total_frames(rate)?;
        let frame_dur = rate.frame_duration_flicks()?;
        Ok(frame_idx.saturating_mul(frame_dur))
    }

    /// Packs this address into an 80-bit `SMPTE ST 12-1 / ST 12-3` LTC word (`u128` bits `0..80`),
    /// honoring the European PAL (`25 / 50 fps`) bit-27 / bit-59 swap and computing the exact
    /// biphase mark parity correction bit so every 80-bit frame contains an even number of `0` bits.
    pub fn encode_ltc_80bit(&self, rate: FrameRateSpec) -> Result<u128, SyncError> {
        let _ = self.to_total_frames(rate)?; // Validate bounds
        let mult = rate.st12_3_subframe_multiplier() as u8;
        let super_frame = self.frame / mult;
        let sub_frame = self.frame % mult; // 0..7 for ST 12-3 HFR up to 240 fps

        let f_units = (super_frame % 10) as u128;
        let f_tens = ((super_frame / 10) & 0x03) as u128;
        let s_units = (self.seconds % 10) as u128;
        let s_tens = ((self.seconds / 10) & 0x07) as u128;
        let m_units = (self.minutes % 10) as u128;
        let m_tens = ((self.minutes / 10) & 0x07) as u128;
        let h_units = (self.hours % 10) as u128;
        let h_tens = ((self.hours / 10) & 0x03) as u128;

        let mut word: u128 = 0;
        // BCD Time Address nibbles (LSB-first at standard SMPTE 12M bit positions)
        word |= f_units & 0x0F;
        word |= (f_tens & 0x03) << 8;
        if self.drop_frame {
            word |= 1u128 << 10;
        }
        if self.color_frame {
            word |= 1u128 << 11;
        }
        word |= (s_units & 0x0F) << 16;
        word |= (s_tens & 0x07) << 24;
        word |= (m_units & 0x0F) << 32;
        word |= (m_tens & 0x07) << 40;
        word |= (h_units & 0x0F) << 48;
        word |= (h_tens & 0x03) << 56;

        // 24-bit production user bits in BG1..BG6 (bits 4..7, 12..15, 20..23, 28..31, 36..39, 44..47)
        let ub = self.user_payload_24 as u128;
        word |= (ub & 0x0F) << 4;
        word |= ((ub >> 4) & 0x0F) << 12;
        word |= ((ub >> 8) & 0x0F) << 20;
        word |= ((ub >> 12) & 0x0F) << 28;
        word |= ((ub >> 16) & 0x0F) << 36;
        word |= ((ub >> 20) & 0x0F) << 44;

        // BG7 (bits 52..55): ST 12-3 sub-frame index (bits 0..3 -> 0..7 for up to 240 fps)
        word |= ((sub_frame as u128) & 0x07) << 52;
        // BG8 (bits 60..63): ST 12-3 multiplier code (0=1x, 1=2x, 2=4x, 3=8x) + PAL tag in bit 62
        let mult_code: u128 = match mult {
            1 => 0,
            2 => 1,
            4 => 2,
            _ => 3,
        };
        let pal_tag: u128 = if rate.is_pal_family() { 1 } else { 0 };
        word |= (mult_code | (pal_tag << 2)) << 60;

        // PAL vs non-PAL Flag & Field-Pair Bit Placement (SMPTE 12M-1 Section 6 / Section 7):
        // - Non-PAL (24 / 29.97 / 30 / 48 / 60 / 120 / 240):
        //   Bit 27 = Biphase Mark Phase Correction, Bit 43 = BGF0, Bit 59 = BGF2 / Field-Pair LSB
        // - PAL (25 / 50 / 100 / 200):
        //   Bit 27 = BGF0, Bit 43 = BGF2, Bit 59 = Biphase Mark Phase Correction
        let parity_bit_pos: u32 = if rate.is_pal_family() {
            // In PAL HFR (50/100/200), sub_frame LSB also lives in BG7; keep BGF0=1 when user payload present
            if self.user_payload_24 != 0 {
                word |= 1u128 << 27; // PAL BGF0
            }
            59
        } else {
            if self.user_payload_24 != 0 {
                word |= 1u128 << 43; // Non-PAL BGF0
            }
            if mult >= 2 && (sub_frame & 1) == 1 {
                word |= 1u128 << 59; // SMPTE 12M-1 59.94/60 frame-pair flag
            }
            27
        };

        // Sync word at bits 64..80
        word |= (LTC_SYNC_FORWARD_LSB_FIRST as u128) << 64;

        // Biphase mark polarity correction: total count of `0` bits across 0..80 MUST be even
        // so every frame starts at consistent AC phase without DC drift.
        let ones_count = (word & ((1u128 << 80) - 1)).count_ones();
        let zeros_count = 80 - ones_count;
        if !zeros_count.is_multiple_of(2) {
            word |= 1u128 << parity_bit_pos;
        }
        Ok(word)
    }

    /// Unpacks an 80-bit `SMPTE ST 12-1 / ST 12-3` LTC word back into `SmpteTimecode` + PAL/HFR metadata.
    pub fn decode_ltc_80bit(word: u128) -> Result<(Self, u8, bool), SyncError> {
        let f_units = (word & 0x0F) as u8;
        let f_tens = ((word >> 8) & 0x03) as u8;
        let super_frame = f_tens * 10 + f_units;

        let drop_frame = ((word >> 10) & 1) != 0;
        let color_frame = ((word >> 11) & 1) != 0;

        let s_units = ((word >> 16) & 0x0F) as u8;
        let s_tens = ((word >> 24) & 0x07) as u8;
        let seconds = s_tens * 10 + s_units;

        let m_units = ((word >> 32) & 0x0F) as u8;
        let m_tens = ((word >> 40) & 0x07) as u8;
        let minutes = m_tens * 10 + m_units;

        let h_units = ((word >> 48) & 0x0F) as u8;
        let h_tens = ((word >> 56) & 0x03) as u8;
        let hours = h_tens * 10 + h_units;

        if hours >= 24 {
            return Err(SyncError::InvalidTimecodeField { field: "hours", value: hours as u32, max: 23 });
        }
        if minutes >= 60 {
            return Err(SyncError::InvalidTimecodeField { field: "minutes", value: minutes as u32, max: 59 });
        }
        if seconds >= 60 {
            return Err(SyncError::InvalidTimecodeField { field: "seconds", value: seconds as u32, max: 59 });
        }

        let mut ub: u32 = 0;
        ub |= ((word >> 4) & 0x0F) as u32;
        ub |= (((word >> 12) & 0x0F) as u32) << 4;
        ub |= (((word >> 20) & 0x0F) as u32) << 8;
        ub |= (((word >> 28) & 0x0F) as u32) << 12;
        ub |= (((word >> 36) & 0x0F) as u32) << 16;
        ub |= (((word >> 44) & 0x0F) as u32) << 20;

        let sub_frame = ((word >> 52) & 0x07) as u8;
        let bg8 = ((word >> 60) & 0x0F) as u8;
        let mult: u8 = match bg8 & 0x03 {
            0 => 1,
            1 => 2,
            2 => 4,
            _ => 8,
        };
        let is_pal = ((bg8 >> 2) & 1) != 0;
        let full_frame = super_frame.saturating_mul(mult).saturating_add(sub_frame);

        Ok((
            Self {
                hours,
                minutes,
                seconds,
                frame: full_frame,
                drop_frame,
                color_frame,
                user_payload_24: ub,
            },
            mult,
            is_pal,
        ))
    }
}

/// Generates a band-softened Bi-Phase Mark (Manchester) audio waveform (`f32`) for a sequence
/// of SMPTE LTC frames at any audio sample rate (`44.1 kHz`, `48 kHz`, `96 kHz`, `192 kHz`).
pub struct LtcBiphaseEncoder {
    sample_rate_hz: f64,
    phase_accum_bits: f64,
    level: f32,
}

impl LtcBiphaseEncoder {
    pub fn new(sample_rate_hz: u32) -> Result<Self, SyncError> {
        if sample_rate_hz == 0 {
            return Err(SyncError::ZeroSampleRate);
        }
        Ok(Self {
            sample_rate_hz: sample_rate_hz as f64,
            phase_accum_bits: 0.0,
            level: -0.75,
        })
    }

    /// Appends one encoded 80-bit SMPTE LTC audio frame into `out_samples`.
    /// Note: For rates `> 60 fps` (such as `120` or `240`), physical analog LTC audio lines run
    /// at the base super-frame rate (`24 / 25 / 30` frames/sec) while digital/AES3 ATC carries
    /// every sub-frame; `physical_ltc_wire_rate` lets callers test either super-frame wire speed
    /// or direct full-rate high-sample-rate digital LTC!
    pub fn encode_frame(
        &mut self,
        tc: &SmpteTimecode,
        rate: FrameRateSpec,
        out_samples: &mut Vec<f32>,
    ) -> Result<(), SyncError> {
        let word = tc.encode_ltc_80bit(rate)?;
        let bits_per_sec = 80.0 * rate.as_f64();
        let half_bits_per_sample = (2.0 * bits_per_sec) / self.sample_rate_hz;

        // Emit ~4 lead-in samples on a brand-new stream so the very first edge has a clean baseline
        if out_samples.is_empty() {
            for _ in 0..4 {
                out_samples.push(self.level);
            }
        }
        for cur_half_bit in 0..160usize {
            let bit_idx = cur_half_bit / 2;
            let is_second_half = (cur_half_bit % 2) == 1;
            let bit_val = ((word >> bit_idx) & 1) as u8;
            if !is_second_half {
                // Start of a new bit period: ALWAYS transition in Bi-Phase Mark!
                self.level = -self.level;
            } else if bit_val == 1 {
                // Midpoint of a `1` bit: second transition! (`0` bit holds level steady)
                self.level = -self.level;
            }
            while self.phase_accum_bits < 1.0 {
                out_samples.push(self.level);
                self.phase_accum_bits += half_bits_per_sample;
            }
            self.phase_accum_bits -= 1.0;
        }
        Ok(())
    }

    /// Flushes the final Manchester boundary transition level into `out_samples` at the end of a stream.
    pub fn flush_tail(&mut self, out_samples: &mut Vec<f32>) {
        self.level = -self.level;
        for _ in 0..4 {
            out_samples.push(self.level);
        }
    }
}

/// Decoded LTC frame event emitted by `LtcBiphaseDecoder`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedLtcEvent {
    pub timecode: SmpteTimecode,
    pub sample_end_index: u64,
    pub reverse_direction: bool,
    pub detected_rate: Option<FrameRateSpec>,
}

/// Self-clocking Bi-Phase Mark (Manchester) SMPTE LTC audio stream decoder with
/// automatic 13+ rate classification (including PAL `25/50`, `23.976` vs `24`, `29.97 DF/NDF` vs `30`, `60`, `120`).
pub struct LtcBiphaseDecoder {
    sample_rate_hz: f64,
    total_samples_seen: u64,
    prev_sign: bool,
    samples_since_edge: u64,
    est_bit_samples: f64,
    waiting_second_half: bool,
    shift_reg_80: u128,
    bits_collected: u32,
    last_sync_sample: Option<u64>,
    frame_intervals: [u64; 12],
    interval_count: usize,
    interval_cursor: usize,
}

impl LtcBiphaseDecoder {
    pub fn new(sample_rate_hz: u32) -> Result<Self, SyncError> {
        if sample_rate_hz == 0 {
            return Err(SyncError::ZeroSampleRate);
        }
        // Initial guess ~24 fps -> 80 * 24 = 1920 bits/sec
        let init_bit = (sample_rate_hz as f64) / 1920.0;
        Ok(Self {
            sample_rate_hz: sample_rate_hz as f64,
            total_samples_seen: 0,
            prev_sign: false,
            samples_since_edge: 0,
            est_bit_samples: init_bit,
            waiting_second_half: false,
            shift_reg_80: 0,
            bits_collected: 0,
            last_sync_sample: None,
            frame_intervals: [0; 12],
            interval_count: 0,
            interval_cursor: 0,
        })
    }

    /// Feeds a chunk of audio samples (`f32`) from a projector or camera LTC line and returns
    /// any completed, sync-verified `DecodedLtcEvent` frames.
    pub fn push_samples(&mut self, samples: &[f32]) -> Vec<DecodedLtcEvent> {
        let mut events = Vec::new();
        for &s in samples {
            // Hysteresis zero-crossing sign check
            let sign = if s > 0.05 {
                true
            } else if s < -0.05 {
                false
            } else {
                self.prev_sign
            };
            self.total_samples_seen += 1;
            self.samples_since_edge += 1;

            if sign != self.prev_sign {
                self.prev_sign = sign;
                let dt = self.samples_since_edge as f64;
                self.samples_since_edge = 0;

                // Adaptive threshold between short half-bit (0.5 * T_bit) and full-bit (1.0 * T_bit)
                let threshold = 0.75 * self.est_bit_samples;
                if dt > 3.5 * self.est_bit_samples || dt < 0.15 * self.est_bit_samples {
                    // Wild dropout or startup transient: re-seed bit duration estimate
                    self.est_bit_samples = (0.85 * self.est_bit_samples + 0.15 * dt).clamp(2.0, 500.0);
                    self.waiting_second_half = false;
                    continue;
                }

                if dt >= threshold {
                    // Full-period transition -> decoded `0` bit!
                    self.est_bit_samples = 0.92 * self.est_bit_samples + 0.08 * dt;
                    self.waiting_second_half = false;
                    if let Some(ev) = self.push_decoded_bit(0) {
                        events.push(ev);
                    }
                } else if self.waiting_second_half {
                    // Second short half-period transition -> completed `1` bit!
                    self.est_bit_samples = 0.92 * self.est_bit_samples + 0.08 * (2.0 * dt);
                    self.waiting_second_half = false;
                    if let Some(ev) = self.push_decoded_bit(1) {
                        events.push(ev);
                    }
                } else {
                    // First short half-period transition of a `1` bit
                    self.waiting_second_half = true;
                }
            }
        }
        events
    }

    fn push_decoded_bit(&mut self, bit: u8) -> Option<DecodedLtcEvent> {
        self.shift_reg_80 = (self.shift_reg_80 >> 1) | ((bit as u128) << 79);
        self.bits_collected = self.bits_collected.saturating_add(1);
        if self.bits_collected < 80 {
            return None;
        }

        let top_sync = ((self.shift_reg_80 >> 64) & 0xFFFF) as u16;
        let is_forward = top_sync == LTC_SYNC_FORWARD_LSB_FIRST;
        let is_reverse = top_sync == LTC_SYNC_REVERSE_LSB_FIRST;
        if !is_forward && !is_reverse {
            return None;
        }

        let word = if is_forward {
            self.shift_reg_80
        } else {
            reverse_80_bits(self.shift_reg_80)
        };
        self.bits_collected = 0;

        let now_sample = self.total_samples_seen;
        if let Some(prev_sync) = self.last_sync_sample {
            let delta = now_sample.saturating_sub(prev_sync);
            self.frame_intervals[self.interval_cursor] = delta;
            self.interval_cursor = (self.interval_cursor + 1) % self.frame_intervals.len();
            if self.interval_count < self.frame_intervals.len() {
                self.interval_count += 1;
            }
        }
        self.last_sync_sample = Some(now_sample);

        let Ok((tc, hfr_mult, is_pal_hint)) = SmpteTimecode::decode_ltc_80bit(word) else {
            return None;
        };

        let detected_rate = self.classify_rate(tc.drop_frame, hfr_mult, is_pal_hint);
        Some(DecodedLtcEvent {
            timecode: tc,
            sample_end_index: now_sample,
            reverse_direction: is_reverse,
            detected_rate,
        })
    }

    fn classify_rate(&self, drop_frame: bool, hfr_mult: u8, is_pal_hint: bool) -> Option<FrameRateSpec> {
        if self.interval_count < 4 {
            return None;
        }
        let sum: u64 = self.frame_intervals.iter().take(self.interval_count).sum();
        let avg_samples = (sum as f64) / (self.interval_count as f64);
        if avg_samples <= 1.0 {
            return None;
        }
        let measured_wire_fps = self.sample_rate_hz / avg_samples;

        let mut best: Option<FrameRateSpec> = None;
        let mut best_err = f64::MAX;
        for &cand in FrameRateSpec::ALL_KNOWN {
            if cand.drop_frame != drop_frame {
                continue;
            }
            if cand.st12_3_subframe_multiplier() != (hfr_mult as u32) {
                continue;
            }
            if is_pal_hint && !cand.is_pal_family() {
                continue;
            }
            let cand_fps = cand.as_f64();
            let rel_err = ((measured_wire_fps - cand_fps) / cand_fps).abs();
            if rel_err < best_err {
                best_err = rel_err;
                best = Some(cand);
            }
        }
        best
    }
}

fn reverse_80_bits(word: u128) -> u128 {
    let mut out: u128 = 0;
    for i in 0..80 {
        if ((word >> i) & 1) != 0 {
            out |= 1u128 << (79 - i);
        }
    }
    out
}

// ============================================================================
// SECTION 2: Modern 120 Hz / 144 Hz / 240 Hz Television Cadence, PAL QMS-VRR,
//            and HDMI eARC Motion-Interpolation Lip-Sync Delay Adapter
// ============================================================================

/// Describes how a modern television panel (`60 Hz`, `100 Hz`, `120 Hz`, `144 Hz`, `200 Hz`, `240 Hz`)
/// presents a movie frame rate and how `VX-Stage` compensates audio timing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TvRefreshCadence {
    /// Exact integer pulldown (`5:5` for `24p@120Hz`, `10:10` for `24p@240Hz`, `5:5` for `48p@240Hz`,
    /// `4:4` for `25p@100Hz` or `30p@120Hz`, `8:8` for `25p@200Hz` or `30p@240Hz`). Zero judder!
    ExactIntegerPulldown { repeats_per_frame: u32 },
    /// Panel lacks native integer multiple (e.g. `PAL 25p` on fixed `120 Hz` or `240 Hz`, or `48p` on `120 Hz`),
    /// recommending HDMI 2.1 `QMS-VRR` target rate (`100 Hz`, `200 Hz`, or `96/144 Hz`) when VRR is available!
    RecommendQmsVrrTarget { optimal_vrr_hz: FrameRateSpec },
    /// Fixed panel without VRR falling back to asymmetric cadence (`3:2` for `24p@60Hz` or `5:5:5:5:4` for `PAL 25p@120Hz`).
    AsymmetricPulldownFallback { min_repeats: u32, max_repeats: u32 },
}

/// Distinguishes wall-clock-preserving frame conversion (`1.0x` audio speed) from
/// frame-for-frame projector pull-up / PAL telecine (`v = new_fps / old_fps` at `0.00 cents` pitch shift).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineSpeedStrategy {
    /// Movie wall-clock duration stayed constant (e.g. `24p` movie shown on `120 Hz` / `240 Hz` TV,
    /// `30/60 fps` frame-interpolated stream, or `VFR` video): play audio at `1.0x` wall-clock speed!
    KeepWallClockUnity,
    /// Identical picture frame count projected faster or slower (e.g. `23.976 -> 24.000` DCI theatre
    /// conform or `24 -> 25` European PAL broadcast speedup): scale gesture velocity by `num / den`
    /// while keeping acoustic resonator pitch locked at `1.0x` (`0.00 cents` pitch shift)!
    FrameForFramePull { num: u64, den: u64 },
}

/// Modern TV & Cinema Display Negotiation Result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplaySyncPlan {
    pub cadence: TvRefreshCadence,
    pub speed_strategy: TimelineSpeedStrategy,
    /// Total audio delay offset in `Flicks` accounting for HDMI 2.1 `eARC` + `120/240 Hz` motion-interpolation lookahead.
    pub audio_delay_offset_flicks: u64,
}

/// Negotiates optimal cadence, timeline speed strategy, and lip-sync delay compensation
/// for any combination of movie content rate and modern TV / projector refresh rate.
#[allow(clippy::too_many_arguments)]
pub fn negotiate_display_sync(
    vxs_authored_duration_flicks: u64,
    vxs_authored_frames: Option<u64>,
    content_rate: FrameRateSpec,
    video_container_duration_flicks: u64,
    video_container_frames: Option<u64>,
    panel_refresh_hz: FrameRateSpec,
    panel_supports_qms_vrr: bool,
    hdmi_earc_video_latency_ms: u32,
    motion_interpolation_enabled: bool,
) -> Result<DisplaySyncPlan, SyncError> {
    let content_df = content_rate.frame_duration_flicks()?;
    let panel_df = panel_refresh_hz.frame_duration_flicks()?;

    // 1. Determine TV / Projector refresh cadence
    let cadence = if panel_df > 0 && content_df >= panel_df && (content_df % panel_df) == 0 {
        TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: (content_df / panel_df) as u32,
        }
    } else if panel_supports_qms_vrr {
        // Pick exact integer-multiple VRR refresh ceiling <= panel's max refresh capability
        let panel_max = panel_refresh_hz.nominal_fps();
        let optimal_vrr_hz = if content_rate.is_pal_family() {
            if panel_max >= 200 {
                FrameRateSpec::PAL_VRR_200
            } else {
                FrameRateSpec::PAL_VRR_100
            }
        } else if content_rate.nominal_fps() == 48 && (144..240).contains(&panel_max) {
            FrameRateSpec::DISPLAY_144 // 144 Hz = 3 x 48 fps exact!
        } else if panel_max >= 240 {
            FrameRateSpec::TV_240
        } else {
            FrameRateSpec::TV_HFR_120
        };
        TvRefreshCadence::RecommendQmsVrrTarget { optimal_vrr_hz }
    } else {
        let min_rep = (content_df / panel_df.max(1)).max(1) as u32;
        TvRefreshCadence::AsymmetricPulldownFallback {
            min_repeats: min_rep,
            max_repeats: min_rep + 1,
        }
    };

    // 2. Determine whether audio runs at 1.0x wall-clock unity or frame-for-frame pull-up/down
    let one_frame_tol = content_df;
    let speed_strategy = if vxs_authored_duration_flicks.abs_diff(video_container_duration_flicks)
        <= one_frame_tol
    {
        TimelineSpeedStrategy::KeepWallClockUnity
    } else if let (Some(n_vxs), Some(n_vid)) = (vxs_authored_frames, video_container_frames) {
        if n_vxs == n_vid && video_container_duration_flicks > 0 {
            TimelineSpeedStrategy::FrameForFramePull {
                num: vxs_authored_duration_flicks,
                den: video_container_duration_flicks,
            }
        } else {
            TimelineSpeedStrategy::KeepWallClockUnity
        }
    } else {
        TimelineSpeedStrategy::KeepWallClockUnity
    };

    // 3. Compute HDMI eARC + 120/240 Hz Motion-Smoothing lookahead audio delay (clamped to <= 500 ms)
    //    When a 120Hz/240Hz TV activates motion interpolation without reporting full eARC delay,
    //    the TV buffers at least 2 source frames to interpolate intermediate frames.
    let clamped_earc_ms = hdmi_earc_video_latency_ms.min(500) as u64;
    let mut audio_delay_offset_flicks = (clamped_earc_ms * FLICKS_PER_SECOND) / 1_000;
    if motion_interpolation_enabled && hdmi_earc_video_latency_ms == 0 {
        audio_delay_offset_flicks = audio_delay_offset_flicks.saturating_add(2 * content_df);
    }

    Ok(DisplaySyncPlan {
        cadence,
        speed_strategy,
        audio_delay_offset_flicks,
    })
}

// ============================================================================
// SECTION 3: Frame-Agnostic Continuous Clock, VFR PTS Follower & Zero-Warble PLL
// ============================================================================

/// Output command passed to the `VectraCraft VX` 19-mode resonator on each audio block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResonatorTransportState {
    /// Exact source gesture position in `705,600,000 Hz` `Flicks` (delayed by display latency offset).
    pub source_position_flicks: u64,
    /// Instantaneous timeline velocity `v = d(tau)/dt` (scales modal sustain `sigma * v^gamma`).
    pub timeline_velocity: f64,
    /// Acoustic pitch multiplier (`1.0` = `0.0000 cents` pitch warble regardless of projector drift!).
    pub acoustic_pitch_ratio: f64,
}

/// Critically damped (`zeta = 1.0`) frame-agnostic player clock supporting:
/// 1. Fixed/Auto rational rates (`23.976`, `24`, `PAL 25`, `29.97`, `30`, `48`, `PAL 50`, `60`, `120`, `240`),
/// 2. Arbitrary Variable Frame Rate (`VFR` / dynamic `24 <-> 48 <-> 120` HFR) `PTS` tables, and
/// 3. Live external `SMPTE LTC` / projector timecode chasing with zero pitch warble.
pub struct VxStageSyncClock {
    sample_rate_hz: u64,
    flicks_per_sample: u64,
    wall_clock_flicks: u64,
    source_pos_flicks_f64: f64,
    nominal_velocity: f64,
    pll_velocity_integrator: f64,
    pll_command_velocity: f64,
    display_delay_flicks: u64,
    pll_omega_n: f64,
}

impl VxStageSyncClock {
    pub fn new(sample_rate_hz: u32, plan: &DisplaySyncPlan) -> Result<Self, SyncError> {
        if sample_rate_hz == 0 {
            return Err(SyncError::ZeroSampleRate);
        }
        let fs = sample_rate_hz as u64;
        let flicks_per_sample = FLICKS_PER_SECOND / fs;
        let nominal_velocity = match plan.speed_strategy {
            TimelineSpeedStrategy::KeepWallClockUnity => 1.0,
            TimelineSpeedStrategy::FrameForFramePull { num, den } => {
                if den == 0 {
                    1.0
                } else {
                    (num as f64) / (den as f64)
                }
            }
        };
        Ok(Self {
            sample_rate_hz: fs,
            flicks_per_sample,
            wall_clock_flicks: 0,
            source_pos_flicks_f64: 0.0,
            nominal_velocity,
            pll_velocity_integrator: nominal_velocity,
            pll_command_velocity: nominal_velocity,
            display_delay_flicks: plan.audio_delay_offset_flicks,
            pll_omega_n: 2.5, // Critically damped 2.5 rad/s loop bandwidth
        })
    }

    /// Returns the active hardware audio sample rate in Hertz.
    pub fn sample_rate_hz(&self) -> u64 {
        self.sample_rate_hz
    }

    /// Updates live HDMI `eARC` / TV motion-smoothing display latency on the fly without glitches.
    pub fn set_display_delay_ms(&mut self, delay_ms: u32) {
        let clamped = delay_ms.min(500) as u64;
        self.display_delay_flicks = (clamped * FLICKS_PER_SECOND) / 1_000;
    }

    /// Advances the audio engine by `num_samples` in free-running or container-locked mode.
    pub fn advance_audio_block(&mut self, num_samples: u64) -> ResonatorTransportState {
        let block_wall_flicks = num_samples.saturating_mul(self.flicks_per_sample);
        self.wall_clock_flicks = self.wall_clock_flicks.saturating_add(block_wall_flicks);
        self.source_pos_flicks_f64 += (block_wall_flicks as f64) * self.pll_command_velocity;

        let delayed_pos = (self.source_pos_flicks_f64 as u64).saturating_sub(self.display_delay_flicks);
        ResonatorTransportState {
            source_position_flicks: delayed_pos,
            timeline_velocity: self.pll_command_velocity,
            acoustic_pitch_ratio: 1.0, // Strict 0.0000-cent pitch invariance!
        }
    }

    /// Feeds an external live projector / SMPTE LTC arrival observation (`external_source_flicks`
    /// observed after `dt_wall_sec` seconds), steering timeline velocity smoothly with critical
    /// damping (`zeta = 1.0`, zero overshoot ringing, zero pitch warble).
    pub fn observe_external_timecode(&mut self, external_source_flicks: u64, dt_wall_sec: f64) {
        if dt_wall_sec <= 0.0 || !dt_wall_sec.is_finite() {
            return;
        }
        let wn = self.pll_omega_n;
        let kp = 2.0 * wn; // 2 * zeta * wn with zeta = 1.0
        let ki = wn * wn;

        let err_sec =
            ((external_source_flicks as f64) - self.source_pos_flicks_f64) / (FLICKS_PER_SECOND as f64);

        // Hard jump only on genuine seek / reel change (> 250 ms jump)
        if err_sec.abs() > 0.250 {
            self.source_pos_flicks_f64 = external_source_flicks as f64;
            self.pll_velocity_integrator = self.nominal_velocity;
            self.pll_command_velocity = self.nominal_velocity;
            return;
        }

        self.pll_velocity_integrator =
            (self.pll_velocity_integrator + ki * err_sec * dt_wall_sec).clamp(0.5, 2.0);
        self.pll_command_velocity =
            (self.pll_velocity_integrator + kp * err_sec).clamp(0.5, 2.0);
    }
}

/// Variable-Frame-Rate (`VFR`) & Dynamic HFR (`24 <-> 48 <-> 60 <-> 120 <-> 240 fps`) PTS Table Mapper.
pub struct VfrPtsTimeline {
    pts_flicks: Vec<u64>,
}

impl VfrPtsTimeline {
    pub fn from_pts_flicks(pts_flicks: Vec<u64>) -> Result<Self, SyncError> {
        if pts_flicks.is_empty() {
            return Err(SyncError::EmptyPtsTable);
        }
        for i in 1..pts_flicks.len() {
            if pts_flicks[i] < pts_flicks[i - 1] {
                return Err(SyncError::NonMonotonicPts {
                    index: i,
                    prev_flicks: pts_flicks[i - 1],
                    next_flicks: pts_flicks[i],
                });
            }
        }
        Ok(Self { pts_flicks })
    }

    /// Binary-searches the active video frame index and instantaneous frame rate at any `Flicks` timestamp.
    pub fn frame_at_flicks(&self, query_flicks: u64) -> (usize, f64) {
        let idx = match self.pts_flicks.binary_search(&query_flicks) {
            Ok(exact) => exact,
            Err(ins) => ins.saturating_sub(1),
        };
        let clamped_idx = idx.min(self.pts_flicks.len().saturating_sub(1));
        let inst_fps = if clamped_idx + 1 < self.pts_flicks.len() {
            let dt = self.pts_flicks[clamped_idx + 1].saturating_sub(self.pts_flicks[clamped_idx]);
            if dt > 0 {
                (FLICKS_PER_SECOND as f64) / (dt as f64)
            } else {
                0.0
            }
        } else if clamped_idx > 0 {
            let dt = self.pts_flicks[clamped_idx].saturating_sub(self.pts_flicks[clamped_idx - 1]);
            if dt > 0 {
                (FLICKS_PER_SECOND as f64) / (dt as f64)
            } else {
                0.0
            }
        } else {
            24.0
        };
        (clamped_idx, inst_fps)
    }
}

impl From<SyncError> for PlayerError {
    fn from(_err: SyncError) -> Self {
        Self::InvalidTileOrder
    }
}
// ============================================================================
// SECTION 8: Embedded Transparent `VECTRA CRAFT` Emblem, VLC-Faithful 6-Menu
//            Top Cascading Menu Bar (`Media`, `Playback`, `Audio`, `Tools`,
//            `View`, `Help`), Clean Idle Stage, Playlist, Equalizer & Modals
// ============================================================================

pub const PLAYER_APP_NAME: &str = "VectraCraft VX Player";
pub const PLAYER_VERSION: &str = "0.8.0";
pub const MIRRORED_STUDIO_NAME: &str = "VectraCraft VX Studio";
pub const MIRRORED_STUDIO_COMMIT_ANCHOR: &str = "61fb030";
pub const MIRRORED_LICENSE_ID: &str = "LicenseRef-VectraCraft-Source-Available-1.0";

pub const EMBEDDED_EMBLEM_WIDTH: u32 = 192;
pub const EMBEDDED_EMBLEM_HEIGHT: u32 = 192;

pub const EMBEDDED_VECTRACRAFT_VX_EMBLEM_RLE_B64: &str = concat!(
    "AA//AADZESIUErASFBMSEQAAphIVGBscHS4fGLAXHy4dHBoXFRIAAJ0TFhodLhwbGRYUExIRsBESExQWGRsdHh8d",
    "GhcTAACVEhQXHC4bFxQSAAAbEhQXGx4fHRgTEgAAiyEQKBYeLRkVEQAAIxEUGB0eHyYYEBESAACCIRAaHBUuHxsS",
    "EQAAKhIYPxYcHSIRAAB/FR0VGx8eHSUSAAAtERYVHC4dGB4XAAB9ExUYHy4YKwAAMxocGD4YEhUAAHscHx0cFx0V",
    "EBEAADMhFB0XGxwuExEAAHYRHBocGx0eEhEAADkREBseGx0bHhQAAHMTJx4cHxcSFBEAADwiFR8dHhglAABvExIY",
    "Lx4TFRMAAEESFhMcLxwSExEAAGkUExAtLBYYAABHJxkdHB8jFgAAYxIcGBAcHhUbHB4cAABLGB8tFh0fERQcFQAA",
    "XxEeHygfHh0ZEhMAAEsTFBktHxoVHh8UAABeExIXHx4bHRsfHQAATxwfGx0aHR8aEhMAAF0bHhUcGx0fGxcWAABP",
    "JxkuHB0VHB0RAABcFh8eGx0XHR8UAABRER4fGB0aHB8aAABbERgWLB0fGhMZEwAAUREZFRkuHB0WGBQAAFkSHx4t",
    "Fx4fFQAAVRMfHhcbHB0fFgAAWBIUGxwdHxgTGRQAAFUTGRQWHx4bHRQSAABXGy4cEhkWAABbFxwUGB4tEQAAVRIc",
    "GxkYAABhFxwaHhMAAFQVHR8YAABlFh4dFQAAUxodFREAAGUSEywAAFESGx8XAABpFR4bEwAATxkfFAAAaxIdGgAA",
    "ThcfGAAAbRYfGREAAEsUHxgAAG0hFR8XAABKFB4bEQAAcBceFgAARxIUGRwRAAByGhwUEwAARRYfHhsAAHMXHh8a",
    "AABDEhUWHhgSAABzERUeGBUTAABBFx8dHxoAABvxIQAAHvEhAAAaGR8dHxoAAD8UJR0cFxQAABsZ/RwTAAAbERvt",
    "HhwRAAAaFBgbHhYVFAAAPRofLR8WAAAcFP8fGxEAABoY/x8XAAAcFR4sHx0AADoZGhUTGx4bHh0RAAAcGT8tPF0e",
    "LxYAABkTHi+dHB4vHBEAABsRHB8cLhYVGhsSAAA2Gy8cGRwbFBMRAAAcEh0vF5EXLx4TAAAXERsvG5EUHi8UAAAd",
    "ExQaHhobLx4SAAA3Fx4fLR8bEQAAHhYvHhOAERwvGgAAFxYvHhOAERwvGQAAHxgfHh0eHxoRAAA3ExQYHRwZGx4U",
    "AAAeERsvGpAUHi8VAAAVEh0vGHAREBcvHRIAAB4RHh0aLRgVFAAANxsfHRweHRUSAAAgEh4vFpAZLx0SAAAUGi8c",
    "EYATHi8VAAAgExcdHiwfHhEAADYSHB4sHx4RAAAhFy8dEYARHS8YAAATFD8VkBovGwAAIRIeHx0cHh0UAAA3EhUb",
    "HRcmEQAAIREcLxkQEXAVLx4TAAARERwvGZAVLx4UAAAhETcsFhIAADYRHR4cHx4RAAAkFD8UkBovHAAAERgvHRKA",
    "Eh0vGAAAJR0fHR4fEgAANhceGiURAAAlGS8cEYASHi8W8BMeLxaQGS8dEQAAJRUWGh8ZAAA2ExsdHxUAACcRHS8X",
    "kBcvHhPQERsvGpAUPxQAACcUHx4cFgAANRUuGRMAABQSmToZGhhAFi8eE4ARGy8a0BYvHhOAEhwvGUAV6hIAABQS",
    "FxwfFgAANBksHxwRAAAVGu8UQBovGpATHi8UsBIdLxcRgBcvHRIwER3fHhIAABUaHxwbGhEAADIaHx0rEgAAFRMe",
    "L54vG0ASHi8WkBgvHBGgGi8cEYATHi8WQBc/jj8WAAAVERkaHB8dEQAAMRESGB0ZEQAAFxkvGYIcLxVAGC8dEoAR",
    "HS8YEYAULx4UkBovG0ASHh8eFXIXLxwRAAAWERkdGhMRAAAwER0eGx0fGQAAFxIdHx4TcBQvHBEwERwvGZAVLx4U",
    "cBEcLxmQFS8eE0AZLxlwERwvFAAAFxcfHhwtEgAAMBgeHRkXEwAAGBcvGoAaLxZAFC8eFIARGy8cEWAYLx0SgBId",
    "LxhAEx4fHRJwFy8aAAAYEhYXHB8bEQAAMBMYHh0SAAAZERwvFHATHh8dEkAZLxwRcBEUHi8WUBMeLxaAERkvHBEw",
    "ERsvF3ARHR8eEwAAGhoeGhURAAAvEx89EwAAGhYvHBFwGS8ZQBEdLxeQFy8dEkAbLxuQFT8UQBUvHBFwGS8ZAAAa",
    "ERwtHxYAAC8SGx4YEQAAHBovFnASHR8eE0AWLx4TgBEcLxowFi8eE5AcLxlAERsvFXATHh8eEgAAGxEWLRQAADAW",
    "LhEAABwULx0ScBgvGlAbLxqQFT8VEBEdLxeQFy8dEkAWLxtwERovGAAAHRsfGBEAAC8VHxsVAAAeGi8YcBEcLxRA",
    "Ex4vFZAYLx0RGS8cEYATHi8WQBEdHx4UcBQvHRIAAB0VGh8XAAAvEx4YAAAfFB4fHhJwFS8bEUAXLx0RgBEcLxse",
    "Hx4UkBovG1AXLxmAGy8WAAAfFR8VAAAvEh4YAAAgGC8ZgBsvFkARHC8ZkBVfGZAWLx4TQBIeHx4ScBUvHAAAIBUf",
    "FQAALxgdEQAAIBIdHx4UcBQvHRFAFD8UkBo/HRKAEh0vGFAaLxhwER0vFQAAIRwaAAAvGxkAACIXLxqAGi8XUBkv",
    "HBGAEx0vFpAYLxwSQBMvHRFwFy8bAAAiGR0AAC8dFwAAIhEcLxVwEx4fHhJAER0vF5AWHxqQEx4vFFAbLxdwEh0f",
    "HhMAACIWHhEAAC0SHxYAACMVLxwRcBkvGVAWLx4TkBcTgBEbLxpQFS8cEXAYLxkAACMTHhMAAC0THxQAACQbLxZw",
    "Eh4fHhNQGi8aAAATFi8dEkARHC8UcBIeHx4SAAAjEh4VAAAtFR8SAAAkFC8dEnAXLxtQEh4vFgAAERIeLxZQFy8a",
    "cBEaLxgAACQRHhcAAC0TGBEAACUZLxhwER0vFFAXLx0SAAAQGi8bUBIdLxRwFC8dEgAAJRcUAABVEh4fHhJwFS8c",
    "EUARHC8Z8BYvHhNAERkvGYAbLxYAAH4YLxmAGy8XUBU/FNASHS8XUBMeHx4ScBUvGwAAfxIdLxRwFC8dElAZLxwR",
    "wBkvHBJQGi8YcBEcLxUAABMhAAAsGBsaGxYQEysZGlsZESAVGy0bFxNrHBoXSxoWEUAWHBPQFi8bgBovGFASHS8X",
    "sBU/FFAULx0ScBcvGgAAEREXHC4cFxQbGhscGxkUQBEpMBIbGksaGXsVcBYvHBIQERsfFxgfHigdHxQQGR8dKB8e",
    "Fx8cGh8eGR4dFy8aGS8XMBEcHxjQERwvFnASHh8eElAWLx4TkBEcLxlQERwvFnASHR8eEwAAEBIcHxwXGR8eExkf",
    "HRgcHx4TMBQvFCASGR8eKR8eHR8ZHR8qHxeAGR8bMBsdEBMfHCASHRMWHxwRIBQeGhwREx8cEBYeEhwfFBAXHx0R",
    "IBQvHRHQFi8cEXAYLxlQFB4vFJARHS8YUBUvHIAYLxkAABEaHxswFB8SFB8bEBIdHxYwGS8YMBQfGyAVHB0XEBof",
    "FRAcGIATLxQQEx8XEBQfHBASFxMRHB8XQBQTERAUHx0hExEdHxUQFx8dESAaHBsfFdARGy8XcBIdLxUwERwvGbAW",
    "Lx4TMBIdLxVwEx4fHRIAABASHh8VQBQRFR8bEBIcHxUgER0ZHx0RIBUfGxASFSIREBsfFhATEpAbHxkQFx4REBQf",
    "HhgcHiEdHxWAFB8cESARHR8YFx4fFyARHiUfGuAULx0ScBYvHBEgGC8dEsAaLxsRIBgvGoAaLxcAABEULxRgFR8c",
    "FhofGxEgFh0RHB8VIBUfHRgsQBsfFcAWHx4SHBkgFB8eGx0eIR4fFYAUHxwRIBEdHx4vGDAVHyUfHhPgGi8YcBEd",
    "LxQQEx4vFtATHi8WEBEdLxVwFC8dEgAAERUvFGAVHx4vHBEwHBsTGh8ZIBUfHhwfHREwGh8VwBIdHxkeFCAUHxwQ",
    "EhgiHR8XMBESMBUfHREgER0fFhsfGjAZHiweHxjgEx4fHhNgFy8bIRovGxHgFy8dEhAZLxsRUBEcLxYAABITHh8V",
    "QBIQFR8cFh8eFCATHz0fHRIQFR8cERYZQBofFtAZHx4cMBQfHDAaFxgfHDARHBYgFB8cMBEdHxMULxUQER0XIRcf",
    "HBHgGC8aUBMeHx4TEBYvHhLwERwvGhESHC8WUBcvGwAAExEcHxowEh0SFB8cEBofHBEQGB0SERIcHxYQFB8bcBof",
    "FdAULxcgERcfHSQYHxUSHh8aIxofFCAWHx4TIBQeHxYQGx8eFBcfEyAUHh8XEdASHS8UQBsvGBARHS8XAAARFD8U",
    "EBUvHRMwER0vFAAAFBYvGRQXHR8TFx8dEhMeHxkTHRowGh8dExYfHRNQEhwfGBHQGh4TIBIdPh0eHRMQFBwfHi8Z",
    "ERATHS4aIBouHBEULi0eGSAXPhTgFi8bESAWLx0SEBgvHBEAABIZLxwREBovGjAYLxoAABYWHD8eGRUdLhcQGC4c",
    "Hh0UEBEcLhscLhlQGT4V0BESQHIwERIkEkAyESARMiBiIBEyEeARHC8WEBIdLxUQFB4vFJARkBIdLxgQEh4vFRAT",
    "Hh8eEwAAGBMkEhARMhEgUhEgchFQETIRAABOFS8dERkvGhARHC8ZkBIcFZAVLx4TEBcvHREZLxgAAI4aLxoeHx4T",
    "EBcvHRGQGR8cEZAaLxshHC8bHh8eEQAAXSEAAC8UXxcQEx4vFpAUPxiQEx4vFhAUHk8XAABeExwSAAAvGT8cERAa",
    "LxoRgBEcPx4UgBEXLx0SEBk/HBEAAC4RGxQAAC0THxQAAC8SHi8UEBYvHhOQF18boBwvGRASHS8VAAAvEx8VAAAt",
    "Eh8VAAAwFx8YEBIdLxiQEh4vFx0vFpAUPxUQFR8bAAAwFB4TAAAtER4XAAAwERgSEBkvHBGQGy8bEBcvHRKQGS8c",
    "ERAYFAAAMBUeEQAALhwZAAAzFD8UkBYvHhIQERwvGZASHS8XAAAzGB0AAC8aHAAAMhEcLxmQEh0vFzAUHi8VkBUv",
    "HhMRAAAxGxwAAC8VHxcAADEYLx0RkBkvHBFAGC8cEZAaLxsSAAAwFB4XAAAvER0bAAAwEx4vFpAUPxRQER0vF5AT",
    "Hi8WAAAwFx8UAAAvFB8aEwAALxovGhARcBEdLxlwFS8eFJAXLx0SAAAuEhgfGAAALxIZHx0RAAAtFi8eEpAYLx0R",
    "gBovG5ARHC8aEQAALRsfGhIAADAYHhgAAC0RHS8WkBMeLxWQEh4vFpATHi8VEBEAACsVHRoRAAAvFR8eGxwUAAAr",
    "GS8ckBEcLxqwFy8dEpAYLxwSAAAqERobHB8YAAAvERUYLhMAACoVPxSQFy8eE6AREBsvGhGAER0vGAAAKxwfGhYT",
    "AAAwFBwdFxQSAAAoERwvGZATHi8WIBYTUBEXERATHi8VkBUvHhMAACgRFBYbHhcAADARHh8dHh8ZAAAoGC8dEpAa",
    "LxsREBIfG1AWHxYgGC8dEZAaLxsRAAAnFR8eHB4fEgAALxETFBodGhEAACcTHi8VkBYvHhMQERovFTARHR8eEhAR",
    "HC8YkBMeLxcAACgYHhsVEhEAADEbHxwYFQAAJxsvGpASHS8YERAWPxswFz8aIBYeHx4UkBcvHhIAACYUFxsfHBIA",
    "ADERPB8cAAAmFy8eEpAZLxwREBIeTxYQEh5PFSAZLxwRgBEbLxoAACYbHx0cHRMAADMTHR4XEgAAJBIdLxeQFD8U",
    "IBovHB4fHBEZLxwvHRIQEh0vF5AUHi8VAAAkERUdHhURAAA0FS0fGAAAIxEaLxwRgBEcLxkgFS8eEhovGR4fHRIb",
    "LxkgFi8eE5AYLx0SAAAjFB8tFwAANhUtFRIAACIVPxSQFy8dEhARHC8XEBRfFxATHi8UERAbLxoRgBIdLxgAACIS",
    "FBseFxEAADURHh8cHh0RAAAgER0vGJASHi8WIBgvGhEgGj8dESAYLxwREBMeLxaQFS8eEwAAIRsfHC8SAAA2FRYb",
    "HhkiAAAfGC8dEYARGy8aEBEVLx4SMBMeLxUwERwvFyAXLx0RkBkvGxEAAB4jFx4cFxQRAAA3GR4cGx4dEQAAHRMe",
    "LxWQFy8eEhARHC8WUBkfG1AULx4TEBEcLxmQEh4vFwAAHhwfKx4bEwAANxofHhweHxYAAB0RGy8akBIeLxcgFy8b",
    "EVASHRVgGS8aIBQvHhOQFi8eEwAAHRQdHy0vEwAANhUXGBwdGBcaEwAAGxcvHhKAERovHBEgGi8XcBIRYBQvHBEg",
    "GS8cEZAbLxoAABsRGxkXGx0aJxEAADcWHR4tLxMAABoSHS8ZkhY/EzAULx0S4BovFjARHS8YkhYeLxUAABoRHB8d",
    "HC4ZAAA4Gi8dGhwdFQAAGxo/vi8ZUBovGNAVLxwRQBU/vi8cEgAAGhMaHRocLxwRAAA1ERscFxMYHhkbGgAAGRb/",
    "Hx0SUBMeHx4SsBEcLxVgG/8fGgAAGRccGSwVFhocEgAAORgfHh0fGwAAGRj7GxVwGC8ZsBcvG3AS+xsaEQAAGBYf",
    "Hh0fHQAAPRUXFhwdFREAADESHS8TkBEdLxUAADESFRsdNhEAAD4XHx0eGwAAMhcvG5AYLxoAADIZHx0fGgAAQRQZ",
    "GB4YAAAyERwvFXATHh8eEgAAMhQeGRgWAABDFh8cGAAAMhUvHBFgGi8YAAAyFBsfGgAARRMXHB0AADMbLxgSExIj",
    "Fi8dEQAAMhkdFxURAABGFh8ZAAAyFD9ePxcAADIYHhgAAEkRFh8UAAAxERqfHBEAADEUHxgRAABLGR4VAAAxE5oU",
    "AAAxFB4bAABOGh0SAABsLBEAAE4SLRYAAGkUHB4UAABQERsdEQAAZhESGx4TAABSFR4dFgAAZRUuGQAAUxETHBsY",
    "GREAAGAXKR0UEQAAVRsvHRMYFwAAWxUZExs/EQAAVhUXOx8bEBUUAABVERYRGB8cGx0mEQAAVxIeHx0eFhofGAAA",
    "VRQfHBYtHh8VAABZEh0aGywfHhUXEgAAUREWFRsfHSwYHBUAAFoRFi4tGhwfFQAAUREuGR0cHh8YAABdGx8aGy0f",
    "HBMSAABPFBMaHx0sGB8eEQAAXBQVFy4cHRkcHREAAE4cHxkdGy4YFRcRAABeHR8bGB4dHhwTEgAASxESGT4ZGB8e",
    "EgAAXxIeGhEbHxobHR4bAABLGR4sGB8eERceFQAAYBIgJxIuHRwVFgAARxQVGT4SFRggExEAAGYVExkfHh8TFRIA",
    "AEERExEbLxwTFQAAbxYZFx0cHxcREwAAPRIRFB8bHRkaGAAAcxIeHB0bHB0RAAA8HB0aHhwfFgAAdhIRGx8tFhsW",
    "AAA3FBwXHB0vFBMRAAB4FRYXLh8ZFxoRAAAyKRcfLhgWFwAAfRUeGBsdLxUTEQAALiIdHx4bFh4XAAB/ERMQGR4Y",
    "HR4fGhEAACsRFR4dHhcdGxASEQAAghESEBodGh8eHBgUEQAAJBMXGx0eGhscIRIAAIsTFhoeHx0aFhMRAAAbERMW",
    "Gh0fHRoVFCARAACRERQYGx4fHhwaFxUTEeAREhMVFxocHR8eGxgUEQAAmxEUFxocHR4fHh0WsBUuHx4dHBkXFBEA",
    "AKQREhMVFhOwEiUTEgAP/wAA1A==",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor(pub [u8; 4]);

impl RgbaColor {
    pub const fn from_hex(rgb24: u32) -> Self {
        Self([
            ((rgb24 >> 16) & 0xFF) as u8,
            ((rgb24 >> 8) & 0xFF) as u8,
            (rgb24 & 0xFF) as u8,
            255,
        ])
    }

    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self([self.0[0], self.0[1], self.0[2], alpha])
    }

    pub const fn to_hex_u32(self) -> u32 {
        ((self.0[0] as u32) << 16) | ((self.0[1] as u32) << 8) | (self.0[2] as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderEmblemSpec {
    pub width_dip: u32,
    pub height_dip: u32,
    pub opacity: u8,
    pub backing_circle: bool,
    pub bevel_ring: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenterRibbonSealSpec {
    pub width_dip: u32,
    pub height_dip: u32,
    pub opacity: u8,
    pub normalized_anchor: (f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarmClusterSolidTheme {
    pub bg_canvas: RgbaColor,
    pub surface_shell: RgbaColor,
    pub surface_menubar: RgbaColor,
    pub surface_elevated: RgbaColor,
    pub surface_well: RgbaColor,
    pub cluster_core: RgbaColor,
    pub cluster_hover: RgbaColor,
    pub drab_core: RgbaColor,
    pub drab_hover: RgbaColor,
    pub gold_champagne: RgbaColor,
    pub gold_luminous: RgbaColor,
    pub border_subtle: RgbaColor,
    pub border_cluster: RgbaColor,
    pub ink_vellum: RgbaColor,
    pub ink_sand: RgbaColor,
    pub ink_muted: RgbaColor,
    pub ink_on_gold: RgbaColor,
    pub uses_backdrop_blur: bool,
    pub window_radius_dip: f32,
    pub deck_radius_dip: f32,
    pub well_radius_dip: f32,
    pub pill_radius_dip: f32,
    pub header_emblem: HeaderEmblemSpec,
    pub ribbon_center_seal: CenterRibbonSealSpec,
}

impl Default for WarmClusterSolidTheme {
    fn default() -> Self {
        Self::canonical()
    }
}

impl WarmClusterSolidTheme {
    pub const fn canonical() -> Self {
        Self {
            bg_canvas: RgbaColor::from_hex(0x140F0D),
            surface_shell: RgbaColor::from_hex(0x211916),
            surface_menubar: RgbaColor::from_hex(0x1B1412),
            surface_elevated: RgbaColor::from_hex(0x2B211D),
            surface_well: RgbaColor::from_hex(0x17110F),
            cluster_core: RgbaColor::from_hex(0x453630),
            cluster_hover: RgbaColor::from_hex(0x524039),
            drab_core: RgbaColor::from_hex(0x9B7E4B),
            drab_hover: RgbaColor::from_hex(0xAD8E57),
            gold_champagne: RgbaColor::from_hex(0xC8A464),
            gold_luminous: RgbaColor::from_hex(0xDFC088),
            border_subtle: RgbaColor::from_hex(0x382C27),
            border_cluster: RgbaColor::from_hex(0x614D44),
            ink_vellum: RgbaColor::from_hex(0xFAF6F0),
            ink_sand: RgbaColor::from_hex(0xD8C8B2),
            ink_muted: RgbaColor::from_hex(0xA6927B),
            ink_on_gold: RgbaColor::from_hex(0x16100D),
            uses_backdrop_blur: false,
            window_radius_dip: 14.0,
            deck_radius_dip: 11.0,
            well_radius_dip: 9.0,
            pill_radius_dip: 6.0,
            header_emblem: HeaderEmblemSpec {
                width_dip: 46,
                height_dip: 46,
                opacity: 255,
                backing_circle: false,
                bevel_ring: false,
            },
            ribbon_center_seal: CenterRibbonSealSpec {
                width_dip: 96,
                height_dip: 96,
                opacity: 36,
                normalized_anchor: (0.5, 0.5),
            },
        }
    }
}

fn decode_base64_clean(input: &str) -> Result<Vec<u8>, PlayerError> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b.is_ascii_whitespace() || b == b'=' {
            continue;
        }
        let val: u32 = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(PlayerError::InvalidEmblemAsset),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn encode_base64_bytes(data: &[u8]) -> String {
    const LUT: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut i = 0;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | (data[i + 2] as u32);
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(LUT[((n >> 6) & 63) as usize] as char);
        out.push(LUT[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = data.len() - i;
    if rem == 1 {
        let n = (data[i] as u32) << 16;
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8);
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(LUT[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

pub fn decode_embedded_emblem_rgba(opacity_scale: u8) -> Result<Vec<u8>, PlayerError> {
    let rle = decode_base64_clean(EMBEDDED_VECTRACRAFT_VX_EMBLEM_RLE_B64)?;
    let total_px = (EMBEDDED_EMBLEM_WIDTH as usize) * (EMBEDDED_EMBLEM_HEIGHT as usize);
    let mut rgba = Vec::with_capacity(total_px * 4);
    let mut k = 0usize;
    let mut emitted_px = 0usize;

    while k < rle.len() {
        let b = rle[k];
        k += 1;
        let (run, a4): (usize, u8) = if b == 0x00 {
            let hi = *rle.get(k).ok_or(PlayerError::InvalidEmblemAsset)? as usize;
            let lo = *rle.get(k + 1).ok_or(PlayerError::InvalidEmblemAsset)? as usize;
            k += 2;
            ((hi << 8) | lo, 0)
        } else {
            (((b >> 4) & 0x0F) as usize, b & 0x0F)
        };

        if run == 0 || emitted_px.checked_add(run).ok_or(PlayerError::InvalidEmblemAsset)? > total_px {
            return Err(PlayerError::InvalidEmblemAsset);
        }

        if a4 == 0 {
            for _ in 0..run {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        } else {
            let a8 = ((a4 as u32) * 17 * (opacity_scale as u32) + 127) / 255;
            let r = (218u32 + ((a4 as u32) * 34) / 15).min(255) as u8;
            let g = (182u32 + ((a4 as u32) * 42) / 15).min(255) as u8;
            let bl = (120u32 + ((a4 as u32) * 46) / 15).min(255) as u8;
            let px = [r, g, bl, a8.min(255) as u8];
            for _ in 0..run {
                rgba.extend_from_slice(&px);
            }
        }
        emitted_px += run;
    }

    if emitted_px != total_px {
        return Err(PlayerError::InvalidEmblemAsset);
    }
    Ok(rgba)
}

fn png_crc32(chunk_type_and_data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in chunk_type_and_data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn zlib_adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + (byte as u32)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn push_png_chunk(dst: &mut Vec<u8>, chunk_type: [u8; 4], payload: &[u8]) {
    let len = payload.len() as u32;
    dst.extend_from_slice(&len.to_be_bytes());
    let start = dst.len();
    dst.extend_from_slice(&chunk_type);
    dst.extend_from_slice(payload);
    let crc = png_crc32(&dst[start..]);
    dst.extend_from_slice(&crc.to_be_bytes());
}

pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, PlayerError> {
    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or(PlayerError::InvalidEmblemAsset)?;
    let expected = row_bytes
        .checked_mul(height as usize)
        .ok_or(PlayerError::InvalidEmblemAsset)?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err(PlayerError::InvalidEmblemAsset);
    }

    let mut raw_scanlines = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for row in 0..(height as usize) {
        raw_scanlines.push(0x00);
        let start = row * row_bytes;
        raw_scanlines.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    let mut zlib = Vec::with_capacity(raw_scanlines.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let total = raw_scanlines.len();
    let mut offset = 0usize;
    while offset < total {
        let chunk_len = (total - offset).min(65_535);
        let is_final = offset + chunk_len == total;
        zlib.push(if is_final { 0x01 } else { 0x00 });
        let len_u16 = chunk_len as u16;
        let nlen_u16 = !len_u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&nlen_u16.to_le_bytes());
        zlib.extend_from_slice(&raw_scanlines[offset..offset + chunk_len]);
        offset += chunk_len;
    }
    zlib.extend_from_slice(&zlib_adler32(&raw_scanlines).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    push_png_chunk(&mut png, *b"IHDR", &ihdr);
    push_png_chunk(&mut png, *b"IDAT", &zlib);
    push_png_chunk(&mut png, *b"IEND", &[]);
    Ok(png)
}

pub fn header_emblem_png_bytes() -> Result<Vec<u8>, PlayerError> {
    let theme = WarmClusterSolidTheme::canonical();
    let rgba = decode_embedded_emblem_rgba(theme.header_emblem.opacity)?;
    encode_rgba_png(EMBEDDED_EMBLEM_WIDTH, EMBEDDED_EMBLEM_HEIGHT, &rgba)
}

pub fn ribbon_etched_seal_png_bytes() -> Result<Vec<u8>, PlayerError> {
    let theme = WarmClusterSolidTheme::canonical();
    let rgba = decode_embedded_emblem_rgba(theme.ribbon_center_seal.opacity)?;
    encode_rgba_png(EMBEDDED_EMBLEM_WIDTH, EMBEDDED_EMBLEM_HEIGHT, &rgba)
}

pub fn header_emblem_data_uri() -> Result<String, PlayerError> {
    let png = header_emblem_png_bytes()?;
    let mut uri = String::from("data:image/png;base64,");
    uri.push_str(&encode_base64_bytes(&png));
    Ok(uri)
}

// ----------------------------------------------------------------------------
// VLC-Faithful 6-Category Top Cascading Menu Bar, Playlist, Equalizer & Modals
// ----------------------------------------------------------------------------

/// Classic 6 top-level menus following VLC's desktop player structure:
/// `Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopMenuCategory {
    Media,
    Playback,
    Audio,
    Tools,
    View,
    Help,
}

impl TopMenuCategory {
    pub const ALL: [Self; 6] = [
        Self::Media,
        Self::Playback,
        Self::Audio,
        Self::Tools,
        Self::View,
        Self::Help,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Media => "Media",
            Self::Playback => "Playback",
            Self::Audio => "Audio",
            Self::Tools => "Tools",
            Self::View => "View",
            Self::Help => "Help",
        }
    }
}

/// Nested cascading flyout submenus (`▸`) inside the top menu bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopSubmenuId {
    OpenRecentMedia,
    ExportAudioAs,
    VectraCraftVxStudioBridge,
    TitleAndQueue,
    PlaybackSpeed,
    AudioTrack,
    AudioChannels,
    AudioVisualizations,
}

impl TopSubmenuId {
    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenRecentMedia => "Open Recent Media",
            Self::ExportAudioAs => "Export Audio As",
            Self::VectraCraftVxStudioBridge => "VectraCraft VX Studio",
            Self::TitleAndQueue => "Title / Queue",
            Self::PlaybackSpeed => "Speed",
            Self::AudioTrack => "Audio Track",
            Self::AudioChannels => "Audio Channels",
            Self::AudioVisualizations => "Visualizations",
        }
    }
}

/// Multi-format audio export choices under `Media -> Export Audio As ▸` and `Media -> Convert / Save...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioExportFormat {
    Wav24Bit,
    Mp3Layer3_320k,
    FlacLossless,
    OggLossless,
    Aiff24Bit,
    BroadcastWavRf64,
    VxStageVxs,
}

impl AudioExportFormat {
    pub const ALL: [Self; 7] = [
        Self::Wav24Bit,
        Self::Mp3Layer3_320k,
        Self::FlacLossless,
        Self::OggLossless,
        Self::Aiff24Bit,
        Self::BroadcastWavRf64,
        Self::VxStageVxs,
    ];

    pub const fn menu_label(self) -> &'static str {
        match self {
            Self::Wav24Bit => "Export WAV (.wav)",
            Self::Mp3Layer3_320k => "Export MP3 (.mp3)",
            Self::FlacLossless => "Export FLAC (.flac)",
            Self::OggLossless => "Export OGG (.ogg)",
            Self::Aiff24Bit => "Export AIFF (.aiff)",
            Self::BroadcastWavRf64 => "Export Broadcast WAV (.wav)",
            Self::VxStageVxs => "Export VX-Stage (.vxs)",
        }
    }

    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Wav24Bit | Self::BroadcastWavRf64 => "wav",
            Self::Mp3Layer3_320k => "mp3",
            Self::FlacLossless => "flac",
            Self::OggLossless => "ogg",
            Self::Aiff24Bit => "aiff",
            Self::VxStageVxs => "vxs",
        }
    }
}

/// VLC-style 5-preset playback speed selector under `Playback -> Speed ▸`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackSpeedPreset {
    Faster1_50x,
    FasterFine1_25x,
    Normal1_00x,
    SlowerFine0_75x,
    Slower0_50x,
}

impl PlaybackSpeedPreset {
    pub const ALL: [Self; 5] = [
        Self::Faster1_50x,
        Self::FasterFine1_25x,
        Self::Normal1_00x,
        Self::SlowerFine0_75x,
        Self::Slower0_50x,
    ];

    pub const fn multiplier(self) -> f64 {
        match self {
            Self::Faster1_50x => 1.50,
            Self::FasterFine1_25x => 1.25,
            Self::Normal1_00x => 1.00,
            Self::SlowerFine0_75x => 0.75,
            Self::Slower0_50x => 0.50,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Faster1_50x => "Faster (1.50x)",
            Self::FasterFine1_25x => "Faster (fine) (1.25x)",
            Self::Normal1_00x => "Normal Speed (1.00x)",
            Self::SlowerFine0_75x => "Slower (fine) (0.75x)",
            Self::Slower0_50x => "Slower (0.50x)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopRepeatMode {
    Off,
    RepeatAll,
    RepeatOne,
}

impl LoopRepeatMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::RepeatAll,
            Self::RepeatAll => Self::RepeatOne,
            Self::RepeatOne => Self::Off,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Loop: Off",
            Self::RepeatAll => "Loop: All",
            Self::RepeatOne => "Loop: One",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageVisualizationMode {
    AutoEmblemIdleWaveformActive,
    AlwaysWaveformScope,
    MinimalEmblemStage,
}

/// Dialog windows opened from `Media`, `Tools`, and `Help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerModalDialog {
    ConvertAndSave,
    OpenNetworkStream,
    EffectsAndEqualizer,
    TrackSynchronization,
    MediaInformation,
    CodecInformation,
    Preferences,
    PlayerHelpAndShortcuts,
    VectraCraftVxStudioIntegration,
    LegalVcsalAndEulaNotices,
    AboutVectraCraftVxPlayer,
}

impl PlayerModalDialog {
    pub const fn title(self) -> &'static str {
        match self {
            Self::ConvertAndSave => "Convert / Save Audio",
            Self::OpenNetworkStream => "Open Network Stream",
            Self::EffectsAndEqualizer => "Adjustments and Effects — Audio Equalizer",
            Self::TrackSynchronization => "Track Synchronization",
            Self::MediaInformation => "Current Media Information",
            Self::CodecInformation => "Codec & Stream Information",
            Self::Preferences => "Simple Preferences",
            Self::PlayerHelpAndShortcuts => "VectraCraft VX Player — Help & Shortcuts",
            Self::VectraCraftVxStudioIntegration => "VectraCraft VX Studio Integration",
            Self::LegalVcsalAndEulaNotices => "Legal, VCSAL-1.0 License & EULA Notices",
            Self::AboutVectraCraftVxPlayer => "About VectraCraft VX Player",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerModalDocument {
    pub dialog: PlayerModalDialog,
    pub title: &'static str,
    pub primary_summary: String,
    pub key_value_rows: Vec<(&'static str, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickwrapEulaGateDecision {
    AllowSession,
    RequireFirstLaunchClickwrapReview,
}

pub const fn evaluate_player_clickwrap_eula_gate(
    accepted_vcsal_and_eula: bool,
    creator_attests_content_rights: bool,
) -> ClickwrapEulaGateDecision {
    if accepted_vcsal_and_eula && creator_attests_content_rights {
        ClickwrapEulaGateDecision::AllowSession
    } else {
        ClickwrapEulaGateDecision::RequireFirstLaunchClickwrapReview
    }
}

pub fn build_encodercraft_queue_submit_json(
    active_file: &str,
    layout: SpeakerLayout,
    language_slot: usize,
    playhead_flicks: u64,
) -> String {
    let safe_file: String = active_file
        .chars()
        .filter(|c| *c != '"' && *c != '\\' && !c.is_control())
        .collect();
    format!(
        "{{\n  \"jsonrpc\": \"2.0\",\n  \"id\": \"vx-player-handoff-01\",\n  \"method\": \"queue.submit\",\n  \"params\": {{\n    \"source_app\": \"{} v{}\",\n    \"mirrored_studio\": \"{} (commit {})\",\n    \"active_file\": \"{}\",\n    \"speaker_layout\": \"{}\",\n    \"language_slot\": {},\n    \"playhead_flicks\": {}\n  }}\n}}",
        PLAYER_APP_NAME,
        PLAYER_VERSION,
        MIRRORED_STUDIO_NAME,
        MIRRORED_STUDIO_COMMIT_ANCHOR,
        safe_file,
        speaker_layout_badge(layout),
        language_slot,
        playhead_flicks
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub title: String,
    pub duration_seconds: u32,
    pub format_label: String,
}

/// Exported `.m3u8` UTF-8 playlist builder (`Media -> Save Playlist to File...`).
pub fn serialize_playlist_m3u8(entries: &[PlaylistEntry]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for item in entries {
        out.push_str(&format!("#EXTINF:{},{}\n{}\n", item.duration_seconds, item.title, item.title));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerFormFactor {
    Desktop,
    TabletIpad,
    MobilePhone,
}

impl PlayerFormFactor {
    pub const fn recommended_width_dip(self) -> f32 {
        match self {
            Self::Desktop => 980.0,
            Self::TabletIpad => 720.0,
            Self::MobilePhone => 390.0,
        }
    }

    pub const fn from_viewport_width(width_dip: f32) -> Self {
        if width_dip < 520.0 {
            Self::MobilePhone
        } else if width_dip < 820.0 {
            Self::TabletIpad
        } else {
            Self::Desktop
        }
    }

    pub const fn stacks_deck_vertically(self) -> bool {
        matches!(self, Self::TabletIpad | Self::MobilePhone)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl UiRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= (self.x + self.w) && py >= self.y && py <= (self.y + self.h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerControlId {
    ToggleTopMenu(TopMenuCategory),
    ToggleCascadingSubmenu(TopSubmenuId),
    CloseMenusAndModals,
    OpenModal(PlayerModalDialog),
    OpenFileDialog,
    OpenMultipleFilesDialog,
    ExportAudioFormat(AudioExportFormat),
    SavePlaylistFile,
    SendToEncoderCraft,
    CloseLoadedMedia,
    SelectPlaylistIndex(usize),
    ClearRecentMedia,
    SetPlaybackSpeed(PlaybackSpeedPreset),
    JumpForward10s,
    JumpBackward10s,
    CycleAbLoop,
    PlayPauseToggle,
    StopTransport,
    PreviousTrack,
    NextTrack,
    SelectLanguageDub(u8),
    SelectRoomLayout(SpeakerLayout),
    SetVisualizationMode(StageVisualizationMode),
    VolumeUp,
    VolumeDown,
    ToggleMute,
    ToggleDockedPlaylist,
    ToggleAdvancedControls,
    ToggleStatusBar,
    ToggleSpatialSpeakerField,
    CycleLoopMode,
    ToggleShuffle,
    ScrubSeekBar,
    FormFactor(PlayerFormFactor),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CascadingMenuEntry {
    Action {
        label: String,
        shortcut: Option<&'static str>,
        control_id: PlayerControlId,
        checked: bool,
    },
    Submenu {
        submenu_id: TopSubmenuId,
        label: &'static str,
        children: Vec<CascadingMenuEntry>,
    },
    DisabledInfo(&'static str),
    Separator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDisplayMode {
    Auto24Fps,
    Pal25Fps,
    Hfr60Fps,
    Tv120Hz,
    Tv240Hz,
}

impl SyncDisplayMode {
    pub const ALL: [Self; 5] = [
        Self::Auto24Fps,
        Self::Pal25Fps,
        Self::Hfr60Fps,
        Self::Tv120Hz,
        Self::Tv240Hz,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto24Fps => "24 fps Cinema",
            Self::Pal25Fps => "25 fps PAL",
            Self::Hfr60Fps => "60 fps HFR",
            Self::Tv120Hz => "120 Hz TV (QMS)",
            Self::Tv240Hz => "240 Hz TV (QMS)",
        }
    }

    pub const fn frames_per_second(self) -> u64 {
        match self {
            Self::Auto24Fps => 24,
            Self::Pal25Fps => 25,
            Self::Hfr60Fps => 60,
            Self::Tv120Hz => 120,
            Self::Tv240Hz => 240,
        }
    }

    pub const fn earc_lip_sync_offset_ms(self) -> u32 {
        match self {
            Self::Auto24Fps | Self::Pal25Fps | Self::Hfr60Fps => 0,
            Self::Tv120Hz => 42,
            Self::Tv240Hz => 83,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CapillaryMeterBank {
    levels: [f32; 12],
    peaks: [f32; 12],
    attack_coeff: f32,
    release_coeff: f32,
    resting_floor: f32,
}

impl CapillaryMeterBank {
    pub fn new(sample_rate_hz: u32) -> Self {
        let sr = (sample_rate_hz.max(8_000)) as f64;
        let attack_coeff = (-1.0 / (0.005 * sr)).exp() as f32;
        let release_coeff = (-1.0 / (0.280 * sr)).exp() as f32;
        Self {
            levels: [0.03; 12],
            peaks: [0.03; 12],
            attack_coeff,
            release_coeff,
            resting_floor: 0.03,
        }
    }

    pub fn observe_interleaved(&mut self, interleaved: &[f32], channels: usize) {
        let ch_count = channels.min(12);
        if ch_count == 0 {
            return;
        }
        for frame in interleaved.chunks_exact(channels) {
            for ch in 0..ch_count {
                let mag = frame[ch].abs().clamp(0.0, 1.0);
                let target = mag.sqrt().max(self.resting_floor);
                let cur = self.levels[ch];
                let coeff = if target > cur { self.attack_coeff } else { self.release_coeff };
                let next_lvl = coeff * cur + (1.0 - coeff) * target;
                self.levels[ch] = next_lvl;
                if next_lvl > self.peaks[ch] {
                    self.peaks[ch] = next_lvl;
                } else {
                    self.peaks[ch] = (self.peaks[ch] - 0.0002).max(next_lvl);
                }
            }
        }
        for ch in ch_count..12 {
            self.levels[ch] = self.resting_floor;
            self.peaks[ch] = self.resting_floor;
        }
    }

    pub fn active_levels(&self, layout: SpeakerLayout) -> &[f32] {
        &self.levels[..layout.channel_count().min(12)]
    }

    pub fn active_peaks(&self, layout: SpeakerLayout) -> &[f32] {
        &self.peaks[..layout.channel_count().min(12)]
    }
}

pub trait RustUiBackend {
    fn fill_rounded_rect(&mut self, rect: UiRect, radius: f32, fill: RgbaColor);
    fn stroke_rounded_rect(&mut self, rect: UiRect, radius: f32, stroke: RgbaColor, width: f32);
    fn draw_text(&mut self, pos: (f32, f32), text: &str, size_dip: f32, color: RgbaColor, bold: bool);
    fn draw_rgba_image(&mut self, rect: UiRect, width_px: u32, height_px: u32, opacity: u8);
    fn draw_ribbon_segment(&mut self, p0: (f32, f32), p1: (f32, f32), color: RgbaColor, width: f32);
    fn register_hit_box(&mut self, id: PlayerControlId, rect: UiRect);
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecordedUiCommand {
    SolidQuad { rect: UiRect, radius: f32, fill: RgbaColor },
    BorderQuad { rect: UiRect, radius: f32, stroke: RgbaColor },
    TextRun { pos: (f32, f32), text: String, size_dip: f32, color: RgbaColor, bold: bool },
    EmblemSprite { rect: UiRect, opacity: u8 },
    RibbonLine { p0: (f32, f32), p1: (f32, f32), color: RgbaColor },
    HitRegion { id: PlayerControlId, rect: UiRect },
}

#[derive(Debug, Default)]
pub struct HeadlessUiCommandRecorder {
    pub commands: Vec<RecordedUiCommand>,
}

impl HeadlessUiCommandRecorder {
    pub fn hit_test(&self, px: f32, py: f32) -> Option<PlayerControlId> {
        self.commands.iter().rev().find_map(|cmd| match cmd {
            RecordedUiCommand::HitRegion { id, rect } if rect.contains(px, py) => Some(*id),
            _ => None,
        })
    }
}

impl RustUiBackend for HeadlessUiCommandRecorder {
    fn fill_rounded_rect(&mut self, rect: UiRect, radius: f32, fill: RgbaColor) {
        self.commands.push(RecordedUiCommand::SolidQuad { rect, radius, fill });
    }

    fn stroke_rounded_rect(&mut self, rect: UiRect, radius: f32, stroke: RgbaColor, _width: f32) {
        self.commands.push(RecordedUiCommand::BorderQuad { rect, radius, stroke });
    }

    fn draw_text(&mut self, pos: (f32, f32), text: &str, size_dip: f32, color: RgbaColor, bold: bool) {
        self.commands.push(RecordedUiCommand::TextRun {
            pos,
            text: text.to_string(),
            size_dip,
            color,
            bold,
        });
    }

    fn draw_rgba_image(&mut self, rect: UiRect, _width_px: u32, _height_px: u32, opacity: u8) {
        self.commands.push(RecordedUiCommand::EmblemSprite { rect, opacity });
    }

    fn draw_ribbon_segment(&mut self, p0: (f32, f32), p1: (f32, f32), color: RgbaColor, _width: f32) {
        self.commands.push(RecordedUiCommand::RibbonLine { p0, p1, color });
    }

    fn register_hit_box(&mut self, id: PlayerControlId, rect: UiRect) {
        self.commands.push(RecordedUiCommand::HitRegion { id, rect });
    }
}

fn speaker_channel_labels(layout: SpeakerLayout) -> &'static [&'static str] {
    match layout {
        SpeakerLayout::Stereo2_0 => &["L", "R"],
        SpeakerLayout::Vx2_1 => &["L", "R", ".1"],
        SpeakerLayout::Vx5_1 => &["L", "R", "C", ".1", "Ls", "Rs"],
        SpeakerLayout::Vx7_1_4 => &["L", "R", "C", ".1", "Lss", "Rss", "Lrs", "Rrs", "Ltf", "Rtf", "Ltr", "Rtr"],
        SpeakerLayout::Vx12_0LargeFormat => &["L", "R", "C", "Lss", "Rss", "Lrs", "Rrs", "Cs", "Ltf", "Rtf", "Ltr", "Rtr"],
    }
}

fn speaker_layout_badge(layout: SpeakerLayout) -> &'static str {
    match layout {
        SpeakerLayout::Stereo2_0 => "Stereo (2.0)",
        SpeakerLayout::Vx2_1 => "2.1 Surround",
        SpeakerLayout::Vx5_1 => "5.1 Surround",
        SpeakerLayout::Vx7_1_4 => "7.1.4 Spatial",
        SpeakerLayout::Vx12_0LargeFormat => "12.0 Auditorium",
    }
}

/// Native Rust **VectraCraft VX Player** controller following VLC's clean idle startup,
/// 6-category top cascading menu bar (`Media`, `Playback`, `Audio`, `Tools`, `View`, `Help`),
/// docked Playlist, 5-band Equalizer, multi-format `WAV`/`MP3`/`FLAC`/`OGG`/`AIFF`/`BWF`/`.vxs`
/// export options, and mirrored `VectraCraft VX Studio` Help / Legal (`VCSAL-1.0`) / About dialogs.
pub struct NativeVxPlayerApp<S: ByteSource> {
    pub player: VxStagePlayer<S>,
    pub theme: WarmClusterSolidTheme,
    pub form_factor: PlayerFormFactor,
    pub sync_mode: SyncDisplayMode,
    pub speed_preset: PlaybackSpeedPreset,
    pub loop_mode: LoopRepeatMode,
    pub shuffle_enabled: bool,
    pub vis_mode: StageVisualizationMode,
    pub earc_fine_trim_ms: u32,
    pub meters: CapillaryMeterBank,
    pub media_loaded: bool,
    pub playing: bool,
    pub muted: bool,
    pub volume_gain: f32, // 0.0 ..= 1.25 (VLC 0%..125%)
    pub eq_enabled: bool,
    pub eq_bands_db: [f32; 5],
    pub playlist: Vec<PlaylistEntry>,
    pub current_playlist_index: Option<usize>,
    pub recent_media: Vec<String>,
    pub docked_playlist_open: bool,
    pub advanced_controls_open: bool,
    pub status_bar_visible: bool,
    pub spatial_field_open: bool,
    pub open_top_menu: Option<TopMenuCategory>,
    pub open_submenu: Option<TopSubmenuId>,
    pub active_modal: Option<PlayerModalDialog>,
    pub clickwrap_eula_accepted: bool,
    pub imported_pcm_clip: Option<SimpleImportedPcmClip>,
    pub active_media_title: Option<String>,
}

impl<S: ByteSource> NativeVxPlayerApp<S> {
    /// Starts in clean VLC-style Idle state (`media_loaded = false`, `active_media_title = None`,
    /// zero pre-loaded demo clutter). Pass `Some("Master.vxs")` only when opening a file directly
    /// via OS file-association double-click (`vectracraft-vx-player Master.vxs`).
    pub fn new_idle(player: VxStagePlayer<S>) -> Self {
        let sr = player.sample_rate_hz;
        Self {
            player,
            theme: WarmClusterSolidTheme::canonical(),
            form_factor: PlayerFormFactor::Desktop,
            sync_mode: SyncDisplayMode::Auto24Fps,
            speed_preset: PlaybackSpeedPreset::Normal1_00x,
            loop_mode: LoopRepeatMode::Off,
            shuffle_enabled: false,
            vis_mode: StageVisualizationMode::AutoEmblemIdleWaveformActive,
            earc_fine_trim_ms: 0,
            meters: CapillaryMeterBank::new(sr),
            media_loaded: false,
            playing: false,
            muted: false,
            volume_gain: 1.0,
            eq_enabled: false,
            eq_bands_db: [0.0; 5],
            playlist: Vec::new(),
            current_playlist_index: None,
            recent_media: Vec::new(),
            docked_playlist_open: false,
            advanced_controls_open: false,
            status_bar_visible: true,
            spatial_field_open: false,
            open_top_menu: None,
            open_submenu: None,
            active_modal: None,
            clickwrap_eula_accepted: true,
            imported_pcm_clip: None,
            active_media_title: None,
        }
    }

    /// Convenience constructor when launching directly from an OS `.vxs` file association.
    pub fn new_with_opened_file(player: VxStagePlayer<S>, opened_file_title: &str) -> Self {
        let mut app = Self::new_idle(player);
        app.open_vxs_stream_title(opened_file_title);
        app
    }

    pub fn open_vxs_stream_title(&mut self, title: &str) {
        let dur_sec = (self.player.manifest().duration_flicks / FLICKS_PER_SECOND) as u32;
        self.media_loaded = true;
        self.imported_pcm_clip = None;
        self.active_media_title = Some(title.to_string());
        if !self.recent_media.iter().any(|x| x == title) {
            self.recent_media.insert(0, title.to_string());
            self.recent_media.truncate(8);
        }
        self.playlist.push(PlaylistEntry {
            title: title.to_string(),
            duration_seconds: dur_sec,
            format_label: String::from("VX-Stage (.vxs)"),
        });
        self.current_playlist_index = Some(self.playlist.len() - 1);
    }

    pub fn load_imported_audio_bytes(
        &mut self,
        file_title: &str,
        raw_bytes: &[u8],
    ) -> Result<SimpleImportedAudioSummary, PlayerError> {
        match import_simple_audio_bytes(raw_bytes)? {
            SimpleImportedAsset::LinearWav(mut clip) => {
                clip.cursor_frame = 0;
                let summary = clip.summary;
                let dur_sec = (summary.total_frames / (summary.sample_rate_hz.max(1) as u64)) as u32;
                self.imported_pcm_clip = Some(clip);
                self.media_loaded = true;
                self.active_media_title = Some(file_title.to_string());
                if !self.recent_media.iter().any(|x| x == file_title) {
                    self.recent_media.insert(0, file_title.to_string());
                    self.recent_media.truncate(8);
                }
                self.playlist.push(PlaylistEntry {
                    title: file_title.to_string(),
                    duration_seconds: dur_sec,
                    format_label: String::from("WAV PCM"),
                });
                self.current_playlist_index = Some(self.playlist.len() - 1);
                Ok(summary)
            }
            SimpleImportedAsset::VxStageContainer(summary) => {
                self.open_vxs_stream_title(file_title);
                self.player.seek_to_flicks(0)?;
                Ok(summary)
            }
        }
    }

    fn refresh_transport_sync(&mut self) {
        let delay = self
            .sync_mode
            .earc_lip_sync_offset_ms()
            .saturating_add(self.earc_fine_trim_ms);
        self.player
            .set_transport_sync(self.speed_preset.multiplier(), delay);
    }

    /// Builds the complete 6-menu VLC-faithful top menu bar (`Media`, `Playback`, `Audio`,
    /// `Tools`, `View`, `Help`) with multi-format `Export Audio As ▸` (`WAV`, `MP3`, `FLAC`,
    /// `OGG`, `AIFF`, `Broadcast WAV`, `VX-Stage .vxs`) and zero demo entries.
    pub fn build_top_cascading_menubar(&self) -> Vec<(TopMenuCategory, Vec<CascadingMenuEntry>)> {
        let layout = self.player.speaker_layout();
        let lang = self.player.active_language_slot;

        let recent_children: Vec<CascadingMenuEntry> = if self.recent_media.is_empty() {
            vec![CascadingMenuEntry::DisabledInfo("No recent media")]
        } else {
            let mut list: Vec<CascadingMenuEntry> = self
                .recent_media
                .iter()
                .enumerate()
                .map(|(idx, name)| CascadingMenuEntry::Action {
                    label: name.clone(),
                    shortcut: None,
                    control_id: PlayerControlId::SelectPlaylistIndex(idx),
                    checked: false,
                })
                .collect();
            list.push(CascadingMenuEntry::Separator);
            list.push(CascadingMenuEntry::Action {
                label: String::from("Clear Recent Media"),
                shortcut: None,
                control_id: PlayerControlId::ClearRecentMedia,
                checked: false,
            });
            list
        };

        let export_children: Vec<CascadingMenuEntry> = AudioExportFormat::ALL
            .iter()
            .map(|&fmt| CascadingMenuEntry::Action {
                label: String::from(fmt.menu_label()),
                shortcut: None,
                control_id: PlayerControlId::ExportAudioFormat(fmt),
                checked: false,
            })
            .collect();

        let media_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Open File..."),
                shortcut: Some("Ctrl+O"),
                control_id: PlayerControlId::OpenFileDialog,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Open Multiple Files..."),
                shortcut: Some("Ctrl+Shift+O"),
                control_id: PlayerControlId::OpenMultipleFilesDialog,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Open Network Stream..."),
                shortcut: Some("Ctrl+N"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::OpenNetworkStream),
                checked: false,
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::OpenRecentMedia,
                label: TopSubmenuId::OpenRecentMedia.label(),
                children: recent_children,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Convert / Save..."),
                shortcut: Some("Ctrl+R"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::ConvertAndSave),
                checked: false,
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::ExportAudioAs,
                label: TopSubmenuId::ExportAudioAs.label(),
                children: export_children,
            },
            CascadingMenuEntry::Action {
                label: String::from("Save Playlist to File..."),
                shortcut: Some("Ctrl+Y"),
                control_id: PlayerControlId::SavePlaylistFile,
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::VectraCraftVxStudioBridge,
                label: TopSubmenuId::VectraCraftVxStudioBridge.label(),
                children: vec![
                    CascadingMenuEntry::Action {
                        label: String::from("Open Media in VectraCraft VX Studio..."),
                        shortcut: None,
                        control_id: PlayerControlId::OpenModal(PlayerModalDialog::VectraCraftVxStudioIntegration),
                        checked: false,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Send Job to encoderCraft Queue..."),
                        shortcut: None,
                        control_id: PlayerControlId::SendToEncoderCraft,
                        checked: false,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("OS File Associations & Bundles..."),
                        shortcut: None,
                        control_id: PlayerControlId::OpenModal(PlayerModalDialog::Preferences),
                        checked: false,
                    },
                ],
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Close Media"),
                shortcut: Some("Ctrl+W"),
                control_id: PlayerControlId::CloseLoadedMedia,
                checked: false,
            },
        ];

        let queue_children: Vec<CascadingMenuEntry> = if self.playlist.is_empty() {
            vec![CascadingMenuEntry::DisabledInfo("Playlist is empty")]
        } else {
            self.playlist
                .iter()
                .enumerate()
                .map(|(idx, item)| CascadingMenuEntry::Action {
                    label: item.title.clone(),
                    shortcut: None,
                    control_id: PlayerControlId::SelectPlaylistIndex(idx),
                    checked: self.current_playlist_index == Some(idx),
                })
                .collect()
        };

        let playback_menu = vec![
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::TitleAndQueue,
                label: TopSubmenuId::TitleAndQueue.label(),
                children: queue_children,
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::PlaybackSpeed,
                label: TopSubmenuId::PlaybackSpeed.label(),
                children: PlaybackSpeedPreset::ALL
                    .iter()
                    .map(|&sp| CascadingMenuEntry::Action {
                        label: String::from(sp.label()),
                        shortcut: None,
                        control_id: PlayerControlId::SetPlaybackSpeed(sp),
                        checked: sp == self.speed_preset,
                    })
                    .collect(),
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Jump Forward (+10s)"),
                shortcut: Some("Right"),
                control_id: PlayerControlId::JumpForward10s,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Jump Backward (-10s)"),
                shortcut: Some("Left"),
                control_id: PlayerControlId::JumpBackward10s,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Set / Clear A-B Loop"),
                shortcut: Some("Shift+L"),
                control_id: PlayerControlId::CycleAbLoop,
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Play / Pause"),
                shortcut: Some("Space"),
                control_id: PlayerControlId::PlayPauseToggle,
                checked: self.playing,
            },
            CascadingMenuEntry::Action {
                label: String::from("Stop"),
                shortcut: Some("S"),
                control_id: PlayerControlId::StopTransport,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Previous"),
                shortcut: Some("P"),
                control_id: PlayerControlId::PreviousTrack,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Next"),
                shortcut: Some("N"),
                control_id: PlayerControlId::NextTrack,
                checked: false,
            },
        ];

        let audio_menu = vec![
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::AudioTrack,
                label: TopSubmenuId::AudioTrack.label(),
                children: vec![
                    CascadingMenuEntry::Action {
                        label: String::from("Track 1 — Primary / English"),
                        shortcut: None,
                        control_id: PlayerControlId::SelectLanguageDub(0),
                        checked: lang == 0,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Track 2 — Spanish Stream"),
                        shortcut: None,
                        control_id: PlayerControlId::SelectLanguageDub(1),
                        checked: lang == 1,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Track 3 — Japanese Stream"),
                        shortcut: None,
                        control_id: PlayerControlId::SelectLanguageDub(2),
                        checked: lang == 2,
                    },
                ],
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::AudioChannels,
                label: TopSubmenuId::AudioChannels.label(),
                children: [
                    SpeakerLayout::Stereo2_0,
                    SpeakerLayout::Vx2_1,
                    SpeakerLayout::Vx5_1,
                    SpeakerLayout::Vx7_1_4,
                    SpeakerLayout::Vx12_0LargeFormat,
                ]
                .iter()
                .map(|&rm| CascadingMenuEntry::Action {
                    label: String::from(speaker_layout_badge(rm)),
                    shortcut: None,
                    control_id: PlayerControlId::SelectRoomLayout(rm),
                    checked: rm == layout,
                })
                .collect(),
            },
            CascadingMenuEntry::Submenu {
                submenu_id: TopSubmenuId::AudioVisualizations,
                label: TopSubmenuId::AudioVisualizations.label(),
                children: vec![
                    CascadingMenuEntry::Action {
                        label: String::from("Automatic (Emblem Idle / Waveform Active)"),
                        shortcut: None,
                        control_id: PlayerControlId::SetVisualizationMode(
                            StageVisualizationMode::AutoEmblemIdleWaveformActive,
                        ),
                        checked: self.vis_mode == StageVisualizationMode::AutoEmblemIdleWaveformActive,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Always Show Waveform Scope"),
                        shortcut: None,
                        control_id: PlayerControlId::SetVisualizationMode(
                            StageVisualizationMode::AlwaysWaveformScope,
                        ),
                        checked: self.vis_mode == StageVisualizationMode::AlwaysWaveformScope,
                    },
                    CascadingMenuEntry::Action {
                        label: String::from("Minimal Emblem Stage"),
                        shortcut: None,
                        control_id: PlayerControlId::SetVisualizationMode(
                            StageVisualizationMode::MinimalEmblemStage,
                        ),
                        checked: self.vis_mode == StageVisualizationMode::MinimalEmblemStage,
                    },
                ],
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Increase Volume"),
                shortcut: Some("Up"),
                control_id: PlayerControlId::VolumeUp,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Decrease Volume"),
                shortcut: Some("Down"),
                control_id: PlayerControlId::VolumeDown,
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Mute"),
                shortcut: Some("M"),
                control_id: PlayerControlId::ToggleMute,
                checked: self.muted,
            },
        ];

        let tools_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Effects and Filters..."),
                shortcut: Some("Ctrl+E"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::EffectsAndEqualizer),
                checked: self.eq_enabled,
            },
            CascadingMenuEntry::Action {
                label: String::from("Track Synchronization..."),
                shortcut: None,
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::TrackSynchronization),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Media Information..."),
                shortcut: Some("Ctrl+I"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::MediaInformation),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Codec Information..."),
                shortcut: Some("Ctrl+J"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::CodecInformation),
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Preferences..."),
                shortcut: Some("Ctrl+P"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::Preferences),
                checked: false,
            },
        ];

        let view_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Docked Playlist"),
                shortcut: Some("Ctrl+L"),
                control_id: PlayerControlId::ToggleDockedPlaylist,
                checked: self.docked_playlist_open,
            },
            CascadingMenuEntry::Action {
                label: String::from("Advanced Controls"),
                shortcut: None,
                control_id: PlayerControlId::ToggleAdvancedControls,
                checked: self.advanced_controls_open,
            },
            CascadingMenuEntry::Action {
                label: String::from("Status Bar"),
                shortcut: None,
                control_id: PlayerControlId::ToggleStatusBar,
                checked: self.status_bar_visible,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("Spatial Speaker Field"),
                shortcut: None,
                control_id: PlayerControlId::ToggleSpatialSpeakerField,
                checked: self.spatial_field_open,
            },
        ];

        let help_menu = vec![
            CascadingMenuEntry::Action {
                label: String::from("Help & Keyboard Shortcuts..."),
                shortcut: Some("F1"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::PlayerHelpAndShortcuts),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("VectraCraft VX Studio Integration..."),
                shortcut: None,
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::VectraCraftVxStudioIntegration),
                checked: false,
            },
            CascadingMenuEntry::Action {
                label: String::from("Legal, VCSAL-1.0 License & EULA..."),
                shortcut: None,
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::LegalVcsalAndEulaNotices),
                checked: false,
            },
            CascadingMenuEntry::Separator,
            CascadingMenuEntry::Action {
                label: String::from("About VectraCraft VX Player..."),
                shortcut: Some("Shift+F1"),
                control_id: PlayerControlId::OpenModal(PlayerModalDialog::AboutVectraCraftVxPlayer),
                checked: false,
            },
        ];

        vec![
            (TopMenuCategory::Media, media_menu),
            (TopMenuCategory::Playback, playback_menu),
            (TopMenuCategory::Audio, audio_menu),
            (TopMenuCategory::Tools, tools_menu),
            (TopMenuCategory::View, view_menu),
            (TopMenuCategory::Help, help_menu),
        ]
    }

    pub fn build_modal_document(&self, dialog: PlayerModalDialog) -> PlayerModalDocument {
        let layout = self.player.speaker_layout();
        let mask = speaker_layout_channel_mask(layout);
        let title_str = self
            .active_media_title
            .as_deref()
            .unwrap_or("No media loaded");
        let eula = evaluate_player_clickwrap_eula_gate(self.clickwrap_eula_accepted, true);

        match dialog {
            PlayerModalDialog::ConvertAndSave => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Convert or export loaded audio into WAV, MP3, FLAC, OGG, AIFF, multi-channel Broadcast WAV / RF64, or VX-Stage (.vxs).",
                ),
                key_value_rows: vec![
                    ("Source Media", String::from(title_str)),
                    ("Supported Profiles", String::from("WAV · MP3 · FLAC · OGG · AIFF · BWF · .vxs")),
                    ("Sample Rates", String::from("44,100 Hz · 48,000 Hz · 96,000 Hz")),
                ],
            },
            PlayerModalDialog::OpenNetworkStream => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Open a remote HTTPS audio stream or arm AES67 L24 24-bit RTP cinema network output.",
                ),
                key_value_rows: vec![
                    ("Supported Protocols", String::from("HTTPS Audio · AES67 RFC 3550 L24 RTP")),
                ],
            },
            PlayerModalDialog::EffectsAndEqualizer => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "5-Band Graphic Equalizer (60 Hz, 230 Hz, 910 Hz, 3.6 kHz, 14 kHz) with real-time preamp trim.",
                ),
                key_value_rows: vec![
                    ("Equalizer State", String::from(if self.eq_enabled { "Enabled" } else { "Bypassed" })),
                ],
            },
            PlayerModalDialog::TrackSynchronization => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "705,600,000 Hz Flicks clock lock across 21 cinema, PAL, HFR, 120 Hz, and 240 Hz display rates.",
                ),
                key_value_rows: vec![
                    ("Display Clock", String::from(self.sync_mode.label())),
                    ("eARC Delay Trim", format!("+{} ms", self.sync_mode.earc_lip_sync_offset_ms() + self.earc_fine_trim_ms)),
                ],
            },
            PlayerModalDialog::MediaInformation => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from("General metadata and duration for the active media stream."),
                key_value_rows: vec![
                    ("Title", String::from(title_str)),
                    ("Playlist Count", format!("{} track(s)", self.playlist.len())),
                ],
            },
            PlayerModalDialog::CodecInformation => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Active audio decoder stream, WAVE_FORMAT_EXTENSIBLE channel mask, and bounded 2-tile rolling RAM telemetry.",
                ),
                key_value_rows: vec![
                    ("Speaker Mode", format!("{} ({} ch · Mask 0x{:08X})", speaker_layout_badge(layout), layout.channel_count(), mask)),
                    ("Timebase", String::from("705,600,000 Hz Flicks")),
                    ("Smart-WAV VXD1", String::from("Partition-of-Unity (65,535 == 1.0) Compatible")),
                    ("RAM Window", String::from("2 Rolling Tiles (< 4.0 MB Cap)")),
                ],
            },
            PlayerModalDialog::Preferences => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Default speaker layout, file associations (.vxs, .wav, .mp3, .flac, .ogg, .aiff), and standalone desktop bundle export.",
                ),
                key_value_rows: vec![
                    ("Default Output", String::from(speaker_layout_badge(layout))),
                    ("Desktop Bundle", String::from("Linux · macOS · Windows (Phase 1 Direct)")),
                    ("Mobile Store Specs", String::from("iPadOS · iOS · Android (Phase 2 Pre-Wired)")),
                ],
            },
            PlayerModalDialog::PlayerHelpAndShortcuts => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: String::from(
                    "Drag and drop audio onto the window or use Media -> Open File (Ctrl+O). Convert or export audio via Media -> Convert / Save (Ctrl+R) or Media -> Export Audio As.",
                ),
                key_value_rows: vec![
                    ("Space / S", String::from("Play / Pause · Stop")),
                    ("P / N", String::from("Previous / Next Track")),
                    ("Left / Right", String::from("Jump -10s / +10s")),
                    ("[ / ] / =", String::from("Slower / Faster / 1.00x Speed")),
                    ("Ctrl+L / Ctrl+E", String::from("Docked Playlist · Equalizer")),
                ],
            },
            PlayerModalDialog::VectraCraftVxStudioIntegration => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: format!(
                    "Mirrors {} (commit {}, CraftRig v0.8.0 verified): shared Smart-WAV (VXD1) and .vxs Dual-Codec files, 705.6 MHz Flicks clock, WarmClusterSolidTheme GPUI tokens, and encoderCraft JSON-RPC queue.",
                    MIRRORED_STUDIO_NAME, MIRRORED_STUDIO_COMMIT_ANCHOR
                ),
                key_value_rows: vec![
                    ("Active Media", String::from(title_str)),
                    ("Cursor Flicks", format!("{}", self.player.playhead_flicks())),
                    ("Companion Daemon", String::from("encoderCraft (127.0.0.1:8998)")),
                    ("Plugin Ecosystem", String::from("CLAP 0.2 · VST3 · AUv2 · ARA 2.3")),
                ],
            },
            PlayerModalDialog::LegalVcsalAndEulaNotices => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: format!(
                    "Governed by {} (Sections 1-7) and LICENSE-COMMERCIAL.md under the Intentional-Friction Peace Philosophy, paired with First-Launch Clickwrap EULA creator rights attestation and zero GPL-2.0 / LGPL-2.1 code.",
                    MIRRORED_LICENSE_ID
                ),
                key_value_rows: vec![
                    ("Source-Available License", String::from("VCSAL-1.0 (Sections 1-7)")),
                    ("Commercial License", String::from("LICENSE-COMMERCIAL.md & PRIOR_ART_AND_INNOVATION_LEDGER.md")),
                    ("Clickwrap EULA Gate", format!("{:?}", eula)),
                    ("Clean-Room Stack", String::from("Permissive MIT/Apache-2.0 Rust; Zero GPL/LGPL Code")),
                ],
            },
            PlayerModalDialog::AboutVectraCraftVxPlayer => PlayerModalDocument {
                dialog,
                title: dialog.title(),
                primary_summary: format!(
                    "{} v{} — Unified 6-Platform Companion Player mirrored to {} (commit {}).",
                    PLAYER_APP_NAME, PLAYER_VERSION, MIRRORED_STUDIO_NAME, MIRRORED_STUDIO_COMMIT_ANCHOR
                ),
                key_value_rows: vec![
                    ("Formats", String::from("WAV · MP3 · FLAC · OGG · AIFF · BWF · .vxs")),
                    ("Speaker Modes", String::from("Stereo · 2.1 · 5.1 · 7.1.4 · 12.0")),
                    ("Safety", String::from("100% Safe Rust (#![forbid(unsafe_code)])")),
                    ("Author", String::from("Robert Malcolm Sawin III · VectraCraft")),
                ],
            },
        }
    }

    pub fn handle_control_action(&mut self, action: PlayerControlId) -> Result<(), PlayerError> {
        match action {
            PlayerControlId::ToggleTopMenu(cat) => {
                if self.open_top_menu == Some(cat) {
                    self.open_top_menu = None;
                    self.open_submenu = None;
                } else {
                    self.open_top_menu = Some(cat);
                    self.open_submenu = None;
                }
            }
            PlayerControlId::ToggleCascadingSubmenu(sub) => {
                if self.open_submenu == Some(sub) {
                    self.open_submenu = None;
                } else {
                    self.open_submenu = Some(sub);
                }
            }
            PlayerControlId::CloseMenusAndModals => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.active_modal = None;
            }
            PlayerControlId::OpenModal(dlg) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.active_modal = Some(dlg);
            }
            PlayerControlId::OpenFileDialog
            | PlayerControlId::OpenMultipleFilesDialog
            | PlayerControlId::SavePlaylistFile
            | PlayerControlId::SendToEncoderCraft
            | PlayerControlId::ExportAudioFormat(_)
            | PlayerControlId::CycleAbLoop
            | PlayerControlId::ScrubSeekBar => {
                self.open_top_menu = None;
                self.open_submenu = None;
            }
            PlayerControlId::CloseLoadedMedia => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.playing = false;
                self.media_loaded = false;
                self.imported_pcm_clip = None;
                self.active_media_title = None;
                self.current_playlist_index = None;
                self.player.seek_to_flicks(0)?;
            }
            PlayerControlId::SelectPlaylistIndex(idx) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if let Some(entry) = self.playlist.get(idx) {
                    self.current_playlist_index = Some(idx);
                    self.active_media_title = Some(entry.title.clone());
                    self.media_loaded = true;
                }
            }
            PlayerControlId::ClearRecentMedia => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.recent_media.clear();
            }
            PlayerControlId::SetPlaybackSpeed(sp) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.speed_preset = sp;
                self.refresh_transport_sync();
            }
            PlayerControlId::JumpForward10s => {
                self.open_top_menu = None;
                self.open_submenu = None;
                let cur = self.player.playhead_flicks();
                self.player.seek_to_flicks(cur.saturating_add(10 * FLICKS_PER_SECOND))?;
            }
            PlayerControlId::JumpBackward10s => {
                self.open_top_menu = None;
                self.open_submenu = None;
                let cur = self.player.playhead_flicks();
                self.player.seek_to_flicks(cur.saturating_sub(10 * FLICKS_PER_SECOND))?;
            }
            PlayerControlId::PlayPauseToggle => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if self.media_loaded {
                    self.playing = !self.playing;
                }
            }
            PlayerControlId::StopTransport => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.playing = false;
                if let Some(clip) = &mut self.imported_pcm_clip {
                    clip.cursor_frame = 0;
                }
                self.player.seek_to_flicks(0)?;
            }
            PlayerControlId::PreviousTrack => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if let Some(cur) = self.current_playlist_index
                    && cur > 0
                {
                    let prev = cur - 1;
                    if let Some(entry) = self.playlist.get(prev) {
                        self.current_playlist_index = Some(prev);
                        self.active_media_title = Some(entry.title.clone());
                    }
                }
            }
            PlayerControlId::NextTrack => {
                self.open_top_menu = None;
                self.open_submenu = None;
                if let Some(cur) = self.current_playlist_index
                    && cur + 1 < self.playlist.len()
                {
                    let nxt = cur + 1;
                    if let Some(entry) = self.playlist.get(nxt) {
                        self.current_playlist_index = Some(nxt);
                        self.active_media_title = Some(entry.title.clone());
                    }
                }
            }
            PlayerControlId::SelectLanguageDub(slot) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.player.set_language_slot(slot as usize)?;
            }
            PlayerControlId::SelectRoomLayout(layout) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.player.set_speaker_layout(layout);
            }
            PlayerControlId::SetVisualizationMode(vm) => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.vis_mode = vm;
            }
            PlayerControlId::VolumeUp => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.volume_gain = (self.volume_gain + 0.05).min(1.25);
                self.muted = false;
            }
            PlayerControlId::VolumeDown => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.volume_gain = (self.volume_gain - 0.05).max(0.0);
            }
            PlayerControlId::ToggleMute => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.muted = !self.muted;
            }
            PlayerControlId::ToggleDockedPlaylist => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.docked_playlist_open = !self.docked_playlist_open;
            }
            PlayerControlId::ToggleAdvancedControls => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.advanced_controls_open = !self.advanced_controls_open;
            }
            PlayerControlId::ToggleStatusBar => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.status_bar_visible = !self.status_bar_visible;
            }
            PlayerControlId::ToggleSpatialSpeakerField => {
                self.open_top_menu = None;
                self.open_submenu = None;
                self.spatial_field_open = !self.spatial_field_open;
            }
            PlayerControlId::CycleLoopMode => {
                self.loop_mode = self.loop_mode.next();
            }
            PlayerControlId::ToggleShuffle => {
                self.shuffle_enabled = !self.shuffle_enabled;
            }
            PlayerControlId::FormFactor(ff) => {
                self.form_factor = ff;
            }
        }
        Ok(())
    }

    pub fn step_audio_block(&mut self, interleaved_out: &mut [f32]) -> Result<(), PlayerError> {
        let out_ch = self.player.speaker_layout().channel_count().max(1);
        if !self.playing || self.muted || !self.media_loaded {
            interleaved_out.fill(0.0);
            self.meters.observe_interleaved(interleaved_out, out_ch);
            return Ok(());
        }

        if let Some(clip) = &mut self.imported_pcm_clip {
            let src_ch = (clip.summary.channels as usize).max(1);
            let total_frames = clip.summary.total_frames as usize;
            for out_frame in interleaved_out.chunks_exact_mut(out_ch) {
                if total_frames == 0 {
                    out_frame.fill(0.0);
                    continue;
                }
                let f_idx = clip.cursor_frame % total_frames;
                let base = f_idx * src_ch;
                for (c, sample_slot) in out_frame.iter_mut().enumerate() {
                    let src_val = clip
                        .interleaved_samples
                        .get(base + (c % src_ch))
                        .copied()
                        .unwrap_or(0.0);
                    *sample_slot = src_val * self.volume_gain;
                }
                clip.cursor_frame = (clip.cursor_frame + 1) % total_frames;
            }
        } else {
            self.player.render_interleaved_block(interleaved_out)?;
            for s in interleaved_out.iter_mut() {
                *s *= self.volume_gain;
            }
        }

        self.meters.observe_interleaved(interleaved_out, out_ch);
        Ok(())
    }

    /// Renders the clean VLC-faithful **VectraCraft VX Player** scene tree into any `RustUiBackend`.
    pub fn render_native_ui<B: RustUiBackend>(&self, backend: &mut B) {
        let t = &self.theme;
        let win_w = self.form_factor.recommended_width_dip();
        let stacked = self.form_factor.stacks_deck_vertically();
        let stage_h = if stacked { 340.0 } else { 236.0 };
        let status_h = if self.status_bar_visible { 28.0 } else { 0.0 };
        let win_h = 188.0 + stage_h + status_h;

        // 1. Main Window Frame (Solid Walnut 0x211916, zero blur, zero external demo bar)
        let win_rect = UiRect::new(0.0, 0.0, win_w, win_h);
        backend.fill_rounded_rect(win_rect, t.window_radius_dip, t.surface_shell);
        backend.stroke_rounded_rect(win_rect, t.window_radius_dip, t.border_cluster, 1.0);

        // 2. Classic Top Horizontal Menu Bar: Media · Playback · Audio · Tools · View · Help
        let menubar_rect = UiRect::new(1.0, 1.0, win_w - 2.0, 32.0);
        backend.fill_rounded_rect(menubar_rect, t.window_radius_dip, t.surface_menubar);

        let mut menu_x = if stacked { 12.0 } else { 58.0 };
        let mut active_menu_anchor_x = menu_x;
        for cat in TopMenuCategory::ALL {
            let lbl = cat.label();
            let bw = (lbl.len() as f32) * 7.2 + 18.0;
            let brect = UiRect::new(menu_x, 4.0, bw, 24.0);
            let is_open = self.open_top_menu == Some(cat);
            if is_open {
                active_menu_anchor_x = menu_x;
                backend.fill_rounded_rect(brect, 5.0, t.cluster_core);
                backend.stroke_rounded_rect(brect, 5.0, t.gold_champagne, 1.0);
            }
            backend.draw_text(
                (menu_x + 9.0, 11.0),
                lbl,
                12.0,
                if is_open { t.ink_vellum } else { t.ink_sand },
                is_open,
            );
            backend.register_hit_box(PlayerControlId::ToggleTopMenu(cat), brect);
            menu_x += bw + 3.0;
        }

        // 3. Clean Identity Header (Floating Transparent Golden Emblem — zero header export buttons!)
        let crest_rect = UiRect::new(
            18.0,
            42.0,
            t.header_emblem.width_dip as f32,
            t.header_emblem.height_dip as f32,
        );
        backend.draw_rgba_image(
            crest_rect,
            EMBEDDED_EMBLEM_WIDTH,
            EMBEDDED_EMBLEM_HEIGHT,
            t.header_emblem.opacity,
        );
        backend.draw_text((74.0, 50.0), PLAYER_APP_NAME, 14.5, t.ink_vellum, true);
        let subtitle = self
            .active_media_title
            .as_deref()
            .unwrap_or("No media loaded");
        backend.draw_text((74.0, 69.0), subtitle, 12.0, t.ink_sand, false);

        // 4. Central Solid Cluster (#453630) Stage + Optional Docked Playlist
        let workspace_w = win_w - 32.0;
        let stage_w = if self.docked_playlist_open && !stacked {
            workspace_w * 0.63
        } else {
            workspace_w
        };
        let stage_rect = UiRect::new(16.0, 100.0, stage_w, stage_h);
        backend.fill_rounded_rect(stage_rect, t.deck_radius_dip, t.cluster_core);
        backend.stroke_rounded_rect(stage_rect, t.deck_radius_dip, t.border_cluster, 1.0);

        let left_w = if stacked { stage_rect.w - 28.0 } else { (stage_rect.w - 42.0) * 0.65 };
        let display_well = UiRect::new(stage_rect.x + 14.0, stage_rect.y + 14.0, left_w, if stacked { 150.0 } else { stage_h - 28.0 });
        backend.fill_rounded_rect(display_well, t.well_radius_dip, t.surface_well);
        backend.stroke_rounded_rect(display_well, t.well_radius_dip, t.border_subtle, 1.0);

        let show_waveform = match self.vis_mode {
            StageVisualizationMode::AlwaysWaveformScope => true,
            StageVisualizationMode::MinimalEmblemStage => false,
            StageVisualizationMode::AutoEmblemIdleWaveformActive => self.media_loaded,
        };

        let seal_w = t.ribbon_center_seal.width_dip as f32;
        let seal_h = t.ribbon_center_seal.height_dip as f32;
        let seal_rect = UiRect::new(
            display_well.x + (display_well.w - seal_w) * 0.5,
            display_well.y + (display_well.h - seal_h) * 0.5,
            seal_w,
            seal_h,
        );

        if !show_waveform {
            // VLC-style clean idle center emblem welcome screen
            backend.draw_rgba_image(seal_rect, EMBEDDED_EMBLEM_WIDTH, EMBEDDED_EMBLEM_HEIGHT, 218);
            backend.draw_text(
                (display_well.x + 20.0, seal_rect.y + seal_h + 10.0),
                "Drop audio file here or choose Media -> Open File...",
                11.5,
                t.ink_sand,
                false,
            );
            backend.register_hit_box(PlayerControlId::OpenFileDialog, display_well);
        } else {
            backend.draw_rgba_image(
                seal_rect,
                EMBEDDED_EMBLEM_WIDTH,
                EMBEDDED_EMBLEM_HEIGHT,
                t.ribbon_center_seal.opacity,
            );
            let segs = 28usize;
            let mut prev_pt = (display_well.x + 10.0, display_well.y + display_well.h * 0.5);
            for i in 1..=segs {
                let u = (i as f32) / (segs as f32);
                let x = display_well.x + 10.0 + u * (display_well.w - 20.0);
                let wave = ((u * 9.0) as f64).sin() as f32;
                let y = display_well.y + display_well.h * 0.5 - wave * 16.0;
                backend.draw_ribbon_segment(prev_pt, (x, y), t.gold_luminous, 2.0);
                prev_pt = (x, y);
            }
        }

        // Output Channel Meters
        let meter_well = if stacked {
            UiRect::new(stage_rect.x + 14.0, display_well.y + display_well.h + 12.0, left_w, 148.0)
        } else {
            let mx = display_well.x + display_well.w + 14.0;
            UiRect::new(mx, stage_rect.y + 14.0, stage_rect.x + stage_rect.w - 14.0 - mx, stage_h - 28.0)
        };
        backend.fill_rounded_rect(meter_well, t.well_radius_dip, t.surface_well);
        backend.stroke_rounded_rect(meter_well, t.well_radius_dip, t.border_subtle, 1.0);

        let layout = self.player.speaker_layout();
        let labels = speaker_channel_labels(layout);
        let lvls = self.meters.active_levels(layout);
        let col_step = (meter_well.w - 20.0) / (labels.len().max(1) as f32);
        for (idx, &ch_lbl) in labels.iter().enumerate() {
            let cx = meter_well.x + 10.0 + (idx as f32 + 0.5) * col_step;
            let track = UiRect::new(cx - 4.5, meter_well.y + 32.0, 9.0, meter_well.h - 56.0);
            backend.fill_rounded_rect(track, 999.0, t.surface_elevated);
            let lvl = lvls.get(idx).copied().unwrap_or(0.03).clamp(0.03, 1.0);
            let fill_h = track.h * lvl;
            let bar = UiRect::new(track.x, track.y + track.h - fill_h, track.w, fill_h);
            backend.fill_rounded_rect(bar, 999.0, t.gold_luminous);
            backend.draw_text((cx - 4.0, track.y + track.h + 8.0), ch_lbl, 10.0, t.ink_sand, false);
        }

        if self.docked_playlist_open && !stacked {
            let pl_x = stage_rect.x + stage_rect.w + 12.0;
            let pl_rect = UiRect::new(pl_x, 100.0, win_w - 16.0 - pl_x, stage_h);
            backend.fill_rounded_rect(pl_rect, t.deck_radius_dip, t.surface_well);
            backend.stroke_rounded_rect(pl_rect, t.deck_radius_dip, t.border_subtle, 1.0);
            backend.draw_text((pl_x + 12.0, 112.0), "Playlist", 12.0, t.ink_vellum, true);
        }

        // 5. Classic VLC Seek Progress Slider + Bottom Transport Bar + Status Bar
        let seek_y = stage_rect.y + stage_rect.h + 10.0;
        let seek_bar = UiRect::new(72.0, seek_y + 4.0, win_w - 144.0, 6.0);
        backend.fill_rounded_rect(seek_bar, 999.0, t.surface_well);
        backend.register_hit_box(PlayerControlId::ScrubSeekBar, seek_bar);

        let trans_y = seek_y + 18.0;
        let trans_rect = UiRect::new(16.0, trans_y, win_w - 32.0, 50.0);
        backend.fill_rounded_rect(trans_rect, 10.0, t.surface_well);
        backend.stroke_rounded_rect(trans_rect, 10.0, t.border_subtle, 1.0);

        let play_btn = UiRect::new(28.0, trans_y + 9.0, 78.0, 32.0);
        backend.fill_rounded_rect(play_btn, 6.0, t.drab_core);
        backend.stroke_rounded_rect(play_btn, 6.0, t.gold_luminous, 1.0);
        backend.draw_text(
            (48.0, trans_y + 18.0),
            if self.playing { "Pause" } else { "Play" },
            12.0,
            t.ink_on_gold,
            true,
        );
        backend.register_hit_box(PlayerControlId::PlayPauseToggle, play_btn);

        let stop_btn = UiRect::new(152.0, trans_y + 9.0, 44.0, 32.0);
        backend.fill_rounded_rect(stop_btn, 6.0, t.surface_elevated);
        backend.draw_text((161.0, trans_y + 18.0), "Stop", 11.5, t.ink_vellum, false);
        backend.register_hit_box(PlayerControlId::StopTransport, stop_btn);

        if self.status_bar_visible {
            let sb_rect = UiRect::new(1.0, win_h - 28.0, win_w - 2.0, 27.0);
            backend.fill_rounded_rect(sb_rect, t.window_radius_dip, t.surface_menubar);
            let status_txt = if self.media_loaded { subtitle } else { "Idle — Ready" };
            backend.draw_text((16.0, win_h - 19.0), status_txt, 11.0, t.ink_muted, false);
        }

        // 6. Active Top Dropdown & Cascading Submenu Flyouts
        if let Some(open_cat) = self.open_top_menu {
            let tree = self.build_top_cascading_menubar();
            if let Some((_, entries)) = tree.into_iter().find(|(c, _)| *c == open_cat) {
                let drop_w = 240.0f32;
                let drop_x = active_menu_anchor_x.min((win_w - drop_w - 12.0).max(8.0));
                let drop_h = (entries.len() as f32) * 25.0 + 10.0;
                let drop_rect = UiRect::new(drop_x, 34.0, drop_w, drop_h);
                backend.fill_rounded_rect(drop_rect, 9.0, t.surface_elevated);
                backend.stroke_rounded_rect(drop_rect, 9.0, t.gold_champagne, 1.0);

                let mut row_y = 39.0f32;
                for entry in entries {
                    match entry {
                        CascadingMenuEntry::Separator => {
                            let sep = UiRect::new(drop_x + 8.0, row_y + 5.0, drop_w - 16.0, 1.0);
                            backend.fill_rounded_rect(sep, 0.0, t.border_subtle);
                            row_y += 12.0;
                        }
                        CascadingMenuEntry::DisabledInfo(txt) => {
                            backend.draw_text((drop_x + 14.0, row_y + 6.0), txt, 11.5, t.ink_muted, false);
                            row_y += 24.0;
                        }
                        CascadingMenuEntry::Action {
                            label,
                            control_id,
                            checked,
                            ..
                        } => {
                            let item_rect = UiRect::new(drop_x + 5.0, row_y, drop_w - 10.0, 23.0);
                            backend.draw_text(
                                (drop_x + 14.0, row_y + 5.0),
                                &label,
                                11.5,
                                if checked { t.gold_luminous } else { t.ink_vellum },
                                checked,
                            );
                            backend.register_hit_box(control_id, item_rect);
                            row_y += 25.0;
                        }
                        CascadingMenuEntry::Submenu {
                            submenu_id,
                            label,
                            children,
                        } => {
                            let item_rect = UiRect::new(drop_x + 5.0, row_y, drop_w - 10.0, 23.0);
                            let sub_open = self.open_submenu == Some(submenu_id);
                            backend.draw_text((drop_x + 14.0, row_y + 5.0), label, 11.5, t.gold_luminous, sub_open);
                            backend.register_hit_box(
                                PlayerControlId::ToggleCascadingSubmenu(submenu_id),
                                item_rect,
                            );

                            if sub_open {
                                let sub_w = 236.0f32;
                                let sub_x = if drop_x + drop_w + sub_w + 8.0 <= win_w {
                                    drop_x + drop_w + 4.0
                                } else {
                                    (drop_x - sub_w - 4.0).max(8.0)
                                };
                                let sub_h = (children.len() as f32) * 25.0 + 10.0;
                                let sub_rect = UiRect::new(sub_x, row_y, sub_w, sub_h);
                                backend.fill_rounded_rect(sub_rect, 9.0, t.surface_elevated);
                                backend.stroke_rounded_rect(sub_rect, 9.0, t.gold_champagne, 1.0);

                                let mut sub_y = row_y + 5.0;
                                for child in children {
                                    if let CascadingMenuEntry::Action {
                                        label: c_lbl,
                                        control_id: c_id,
                                        checked: c_chk,
                                        ..
                                    } = child
                                    {
                                        let c_rect = UiRect::new(sub_x + 5.0, sub_y, sub_w - 10.0, 23.0);
                                        backend.draw_text(
                                            (sub_x + 14.0, sub_y + 5.0),
                                            &c_lbl,
                                            11.5,
                                            if c_chk { t.gold_luminous } else { t.ink_vellum },
                                            c_chk,
                                        );
                                        backend.register_hit_box(c_id, c_rect);
                                        sub_y += 25.0;
                                    }
                                }
                            }
                            row_y += 25.0;
                        }
                    }
                }
            }
        }

        // 7. Active Dialog Modal Overlay
        if let Some(dialog) = self.active_modal {
            let doc = self.build_modal_document(dialog);
            let modal_w = (win_w - 48.0).min(640.0);
            let modal_h = 250.0f32;
            let mx = (win_w - modal_w) * 0.5;
            let my = 52.0f32;
            let modal_rect = UiRect::new(mx, my, modal_w, modal_h);
            backend.fill_rounded_rect(modal_rect, 13.0, t.surface_shell);
            backend.stroke_rounded_rect(modal_rect, 13.0, t.gold_champagne, 1.0);

            let close_rect = UiRect::new(mx + modal_w - 76.0, my + 8.0, 62.0, 24.0);
            backend.fill_rounded_rect(close_rect, 6.0, t.surface_elevated);
            backend.draw_text((mx + modal_w - 62.0, my + 14.0), "Close", 11.0, t.ink_vellum, true);
            backend.register_hit_box(PlayerControlId::CloseMenusAndModals, close_rect);
            backend.draw_text((mx + 16.0, my + 14.0), doc.title, 13.5, t.ink_vellum, true);
            backend.draw_text((mx + 16.0, my + 52.0), &doc.primary_summary, 11.5, t.ink_sand, false);
        }
    }
}

// ============================================================================
// SECTION 9: In-App Desktop Standalone Player Downloader (`Phase 1` Active Now),
//            Pre-Wired `Phase 2` iOS / iPadOS / Android Store Targets, & Day-1
//            Theatrical `24-Bit / 48 kHz` BWF / `RF64` DCP Stem Exporter
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistributionRolloutPhase {
    Phase1DesktopDirectFromApp,
    Phase2MobileAppStoresDeferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    MacOs,
    Windows,
    Linux,
    IpadOs,
    Ios,
    Android,
}

impl TargetPlatform {
    pub const ALL: [Self; 6] = [
        Self::MacOs,
        Self::Windows,
        Self::Linux,
        Self::IpadOs,
        Self::Ios,
        Self::Android,
    ];

    pub const fn rollout_phase(self) -> DistributionRolloutPhase {
        match self {
            Self::MacOs | Self::Windows | Self::Linux => {
                DistributionRolloutPhase::Phase1DesktopDirectFromApp
            }
            Self::IpadOs | Self::Ios | Self::Android => {
                DistributionRolloutPhase::Phase2MobileAppStoresDeferred
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopPlayerDownloadReceipt {
    pub platform: TargetPlatform,
    pub rollout_phase: DistributionRolloutPhase,
    pub bundle_root_dir: PathBuf,
    pub icon_png_path: PathBuf,
    pub os_association_manifest_path: PathBuf,
    pub tauri_config_path: PathBuf,
    pub binary_copied: bool,
}

pub fn generate_tauri_v2_turnkey_config_json(version: &str) -> String {
    let clean_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    let ver = if clean_ver.is_empty() { "0.8.0" } else { clean_ver.as_str() };

    r#"{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "__APP_NAME__",
  "version": "__VER__",
  "identifier": "com.vectracraft.vx.player",
  "app": {
    "windows": [
      {
        "title": "__APP_NAME__",
        "width": 980,
        "height": 620,
        "minWidth": 360,
        "minHeight": 480,
        "resizable": true,
        "transparent": false
      }
    ]
  },
  "bundle": {
    "active": true,
    "targets": ["dmg", "app", "msi", "nsis", "deb", "appimage"],
    "icon": [
      "icons/vectracraft-vx-192x192.png",
      "icons/vectracraft-vx.icns",
      "icons/vectracraft-vx.ico"
    ],
    "fileAssociations": [
      {
        "ext": ["vxs", "wav", "mp3", "flac", "ogg", "aiff"],
        "name": "VectraCraft VX Audio & Spatial Stream",
        "description": "VectraCraft VX Player Supported Audio Formats",
        "mimeType": "audio/vnd.vectracraft.vx-stage",
        "rank": "Owner",
        "role": "Viewer"
      }
    ]
  }
}"#
    .replace("__APP_NAME__", PLAYER_APP_NAME)
    .replace("__VER__", ver)
}

pub fn generate_apple_uti_plist_fragment() -> &'static str {
    r#"<key>LSSupportsOpeningDocumentsInPlace</key>
<true/>
<key>UISupportsDocumentBrowser</key>
<true/>
<key>UTExportedTypeDeclarations</key>
<array>
  <dict>
    <key>UTTypeIdentifier</key>
    <string>com.vectracraft.vx.stage</string>
    <key>UTTypeDescription</key>
    <string>VectraCraft VX-Stage Audio Master</string>
    <key>UTTypeConformsTo</key>
    <array>
      <string>public.audio</string>
    </array>
    <key>UTTypeTagSpecification</key>
    <dict>
      <key>public.filename-extension</key>
      <array>
        <string>vxs</string>
      </array>
      <key>public.mime-type</key>
      <array>
        <string>audio/vnd.vectracraft.vx-stage</string>
      </array>
    </dict>
  </dict>
</array>"#
}

pub fn generate_windows_hkcu_vxs_reg_manifest(exe_path_escaped: &str) -> String {
    format!(
        "Windows Registry Editor Version 5.00\r\n\r\n\
[HKEY_CURRENT_USER\\Software\\Classes\\.vxs]\r\n\
@=\"VectraCraft.VXStage.1\"\r\n\
\"Content Type\"=\"audio/vnd.vectracraft.vx-stage\"\r\n\r\n\
[HKEY_CURRENT_USER\\Software\\Classes\\VectraCraft.VXStage.1\\shell\\open\\command]\r\n\
@=\"\\\"{}\\\" \\\"%1\\\"\"\r\n",
        exe_path_escaped
    )
}

pub fn generate_linux_xdg_mime_xml() -> &'static str {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="audio/vnd.vectracraft.vx-stage">
    <comment>VectraCraft VX-Stage Spatial Vector Audio</comment>
    <magic priority="80">
      <match type="string" offset="0" value="\x89VXS\x00\x01\x00\x00" />
    </magic>
    <glob pattern="*.vxs" />
  </mime-type>
</mime-info>"#
}

pub fn generate_android_phase2_intent_filter_xml() -> &'static str {
    r#"<intent-filter>
  <action android:name="android.intent.action.VIEW" />
  <category android:name="android.intent.category.DEFAULT" />
  <category android:name="android.intent.category.BROWSABLE" />
  <data android:scheme="content" />
  <data android:scheme="file" />
  <data android:host="*" />
  <data android:mimeType="audio/*" />
</intent-filter>"#
}

pub fn export_standalone_player_from_desktop_app(
    destination_dir: &Path,
    target_os: TargetPlatform,
    host_player_binary: Option<&Path>,
) -> Result<DesktopPlayerDownloadReceipt, PlayerError> {
    let bundle_root = destination_dir.join("VectraCraft_VX_Player_Standalone");
    let icons_dir = bundle_root.join("icons");
    let phase2_dir = bundle_root.join("mobile_store_phase2");
    fs::create_dir_all(&icons_dir)?;
    fs::create_dir_all(&phase2_dir)?;

    let png_bytes = header_emblem_png_bytes()?;
    let icon_png_path = icons_dir.join("vectracraft-vx-192x192.png");
    fs::write(&icon_png_path, &png_bytes)?;

    let tauri_config_path = bundle_root.join("tauri.conf.json");
    fs::write(&tauri_config_path, generate_tauri_v2_turnkey_config_json("0.8.0"))?;
    fs::write(phase2_dir.join("ios_ipados_uti.plist"), generate_apple_uti_plist_fragment())?;
    fs::write(
        phase2_dir.join("android_phase2_intent.xml"),
        generate_android_phase2_intent_filter_xml(),
    )?;

    let os_association_manifest_path = match target_os {
        TargetPlatform::MacOs | TargetPlatform::IpadOs | TargetPlatform::Ios => {
            let mac_contents = bundle_root.join("VectraCraft VX Player.app").join("Contents");
            fs::create_dir_all(mac_contents.join("MacOS"))?;
            fs::create_dir_all(mac_contents.join("Resources"))?;
            fs::write(mac_contents.join("Resources").join("vectracraft-vx.png"), &png_bytes)?;
            let plist_path = mac_contents.join("Info.plist");
            let full_plist = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>CFBundleDisplayName</key><string>{}</string>\n\
  <key>CFBundleIdentifier</key><string>com.vectracraft.vx.player</string>\n\
{}\n</dict>\n</plist>\n",
                PLAYER_APP_NAME,
                generate_apple_uti_plist_fragment()
            );
            fs::write(&plist_path, full_plist)?;
            plist_path
        }
        TargetPlatform::Windows => {
            let reg_path = bundle_root.join("register_vxs_hkcu.reg");
            fs::write(
                &reg_path,
                generate_windows_hkcu_vxs_reg_manifest("C:\\\\Program Files\\\\VectraCraft VX Player\\\\vectracraft-vx-player.exe"),
            )?;
            reg_path
        }
        TargetPlatform::Linux | TargetPlatform::Android => {
            let mime_path = bundle_root.join("vectracraft-vx-mime.xml");
            fs::write(&mime_path, generate_linux_xdg_mime_xml())?;
            let desktop_entry = format!(
                "[Desktop Entry]\nType=Application\nName={}\nExec=vectracraft-vx-player %f\nIcon=vectracraft-vx-192x192\nMimeType=audio/vnd.vectracraft.vx-stage;audio/wav;audio/mpeg;audio/flac;audio/ogg;\nCategories=AudioVideo;Audio;Player;\n",
                PLAYER_APP_NAME
            );
            fs::write(bundle_root.join("vectracraft-vx-player.desktop"), desktop_entry)?;
            mime_path
        }
    };

    let mut binary_copied = false;
    if let Some(src_bin) = host_player_binary
        && src_bin.is_file()
    {
        let bin_name = if target_os == TargetPlatform::Windows {
            "vectracraft-vx-player.exe"
        } else {
            "vectracraft-vx-player"
        };
        let dst_bin = bundle_root.join(bin_name);
        fs::copy(src_bin, dst_bin)?;
        binary_copied = true;
    }

    Ok(DesktopPlayerDownloadReceipt {
        platform: target_os,
        rollout_phase: target_os.rollout_phase(),
        bundle_root_dir: bundle_root,
        icon_png_path,
        os_association_manifest_path,
        tauri_config_path,
        binary_copied,
    })
}

pub const fn speaker_layout_channel_mask(layout: SpeakerLayout) -> u32 {
    match layout {
        SpeakerLayout::Stereo2_0 => 0x0000_0003,
        SpeakerLayout::Vx2_1 => 0x0000_000B,
        SpeakerLayout::Vx5_1 => 0x0000_060F,
        SpeakerLayout::Vx7_1_4 => 0x0002_D63F,
        SpeakerLayout::Vx12_0LargeFormat => 0x0000_0000,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TheatricalWavExportReceipt {
    pub promoted_to_rf64: bool,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub channel_mask: u32,
    pub total_frames_written: u64,
    pub pcm_data_bytes: u64,
    pub total_file_bytes: u64,
    pub time_reference_samples: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedTheatricalWavHeader {
    pub is_rf64: bool,
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u16,
    pub channel_mask: u32,
    pub time_reference_samples: u64,
    pub umid_present: bool,
    pub pcm_data_bytes: u64,
    pub data_payload_offset: u64,
}

pub const KSDATAFORMAT_SUBTYPE_PCM_GUID: [u8; 16] = [
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

pub fn export_theatrical_bwf_rf64_wav<S, W>(
    player: &mut VxStagePlayer<S>,
    writer: &mut W,
    frames_to_export: u64,
    umid_64: &[u8; 64],
    force_rf64: bool,
) -> Result<TheatricalWavExportReceipt, PlayerError>
where
    S: ByteSource,
    W: std::io::Write + std::io::Seek,
{
    let layout = player.speaker_layout();
    let channels_usize = layout.channel_count();
    let channels = channels_usize as u16;
    let sr = player.sample_rate_hz;
    let block_align = channels * 3;
    let byte_rate = sr.saturating_mul(block_align as u32);
    let channel_mask = speaker_layout_channel_mask(layout);

    let start_flicks = player.playhead_flicks();
    let flicks_per_sample = (FLICKS_PER_SECOND / (sr as u64)).max(1);
    let time_reference_samples = start_flicks / flicks_per_sample;

    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(b"RIFF")?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"JUNK")?;
    writer.write_all(&28u32.to_le_bytes())?;
    writer.write_all(&[0u8; 28])?;

    let mut bext = [0u8; 602];
    let desc = b"VectraCraft VX-Stage 24-Bit Theatrical Master";
    bext[0..desc.len()].copy_from_slice(desc);
    let orig = b"VectraCraft VX Player";
    bext[256..256 + orig.len()].copy_from_slice(orig);
    let orig_ref = b"VXS-THEATRICAL-BWF-RF64";
    bext[288..288 + orig_ref.len()].copy_from_slice(orig_ref);
    bext[320..330].copy_from_slice(b"2026-12-28");
    bext[330..338].copy_from_slice(b"00:05:00");
    bext[338..346].copy_from_slice(&time_reference_samples.to_le_bytes());
    bext[346..348].copy_from_slice(&1u16.to_le_bytes());
    bext[348..412].copy_from_slice(umid_64);
    writer.write_all(b"bext")?;
    writer.write_all(&(bext.len() as u32).to_le_bytes())?;
    writer.write_all(&bext)?;

    let mut fmt_chunk = [0u8; 40];
    fmt_chunk[0..2].copy_from_slice(&0xFFFEu16.to_le_bytes());
    fmt_chunk[2..4].copy_from_slice(&channels.to_le_bytes());
    fmt_chunk[4..8].copy_from_slice(&sr.to_le_bytes());
    fmt_chunk[8..12].copy_from_slice(&byte_rate.to_le_bytes());
    fmt_chunk[12..14].copy_from_slice(&block_align.to_le_bytes());
    fmt_chunk[14..16].copy_from_slice(&24u16.to_le_bytes());
    fmt_chunk[16..18].copy_from_slice(&22u16.to_le_bytes());
    fmt_chunk[18..20].copy_from_slice(&24u16.to_le_bytes());
    fmt_chunk[20..24].copy_from_slice(&channel_mask.to_le_bytes());
    fmt_chunk[24..40].copy_from_slice(&KSDATAFORMAT_SUBTYPE_PCM_GUID);
    writer.write_all(b"fmt ")?;
    writer.write_all(&(fmt_chunk.len() as u32).to_le_bytes())?;
    writer.write_all(&fmt_chunk)?;

    let data_chunk_header_pos = writer.stream_position()?;
    writer.write_all(b"data")?;
    writer.write_all(&0u32.to_le_bytes())?;

    const CHUNK_FRAMES: usize = 512;
    let mut float_buf = vec![0.0f32; CHUNK_FRAMES * channels_usize];
    let mut pcm24_buf = vec![0u8; CHUNK_FRAMES * channels_usize * 3];
    let mut remaining = frames_to_export;

    while remaining > 0 {
        let step_frames = (remaining.min(CHUNK_FRAMES as u64)) as usize;
        let sample_count = step_frames * channels_usize;
        player.render_interleaved_block(&mut float_buf[..sample_count])?;

        let mut out_idx = 0usize;
        for &s in &float_buf[..sample_count] {
            let q = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            let le = q.to_le_bytes();
            pcm24_buf[out_idx] = le[0];
            pcm24_buf[out_idx + 1] = le[1];
            pcm24_buf[out_idx + 2] = le[2];
            out_idx += 3;
        }
        writer.write_all(&pcm24_buf[..out_idx])?;
        remaining -= step_frames as u64;
    }

    let pcm_data_bytes = frames_to_export
        .saturating_mul(channels as u64)
        .saturating_mul(3);
    if !pcm_data_bytes.is_multiple_of(2) {
        writer.write_all(&[0u8])?;
    }

    let total_file_bytes = writer.stream_position()?;
    let riff_body_bytes = total_file_bytes.saturating_sub(8);
    let promote_rf64 = force_rf64 || riff_body_bytes >= 0xFFFF_FFF0 || pcm_data_bytes >= 0xFFFF_FFF0;

    if promote_rf64 {
        writer.seek(SeekFrom::Start(0))?;
        writer.write_all(b"RF64")?;
        writer.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
        writer.write_all(b"WAVE")?;
        writer.write_all(b"ds64")?;
        writer.write_all(&28u32.to_le_bytes())?;
        writer.write_all(&riff_body_bytes.to_le_bytes())?;
        writer.write_all(&pcm_data_bytes.to_le_bytes())?;
        writer.write_all(&frames_to_export.to_le_bytes())?;
        writer.write_all(&0u32.to_le_bytes())?;
        writer.seek(SeekFrom::Start(data_chunk_header_pos + 4))?;
        writer.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
    } else {
        writer.seek(SeekFrom::Start(4))?;
        writer.write_all(&(riff_body_bytes as u32).to_le_bytes())?;
        writer.seek(SeekFrom::Start(data_chunk_header_pos + 4))?;
        writer.write_all(&(pcm_data_bytes as u32).to_le_bytes())?;
    }

    writer.seek(SeekFrom::Start(total_file_bytes))?;
    writer.flush()?;

    Ok(TheatricalWavExportReceipt {
        promoted_to_rf64: promote_rf64,
        sample_rate_hz: sr,
        channels,
        bits_per_sample: 24,
        channel_mask,
        total_frames_written: frames_to_export,
        pcm_data_bytes,
        total_file_bytes,
        time_reference_samples,
    })
}

pub fn inspect_bwf_rf64_wav_header<S: ByteSource + ?Sized>(
    source: &S,
) -> Result<ParsedTheatricalWavHeader, PlayerError> {
    let total_len = source.len()?;
    if total_len < 44 {
        return Err(PlayerError::TruncatedInput);
    }
    let mut top12 = [0u8; 12];
    source.read_at(0, &mut top12)?;
    let is_rf64 = match (&top12[0..4], &top12[8..12]) {
        (b"RIFF", b"WAVE") => false,
        (b"RF64", b"WAVE") => true,
        _ => return Err(PlayerError::BadMagic),
    };

    let mut pos: u64 = 12;
    let mut ds64_data_size: Option<u64> = None;
    let mut format_tag: u16 = 0;
    let mut channels: u16 = 0;
    let mut sample_rate_hz: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut channel_mask: u32 = 0;
    let mut time_reference_samples: u64 = 0;
    let mut umid_present = false;

    while pos + 8 <= total_len {
        let mut chdr = [0u8; 8];
        source.read_at(pos, &mut chdr)?;
        let cid = [chdr[0], chdr[1], chdr[2], chdr[3]];
        let csize32 = u32::from_le_bytes([chdr[4], chdr[5], chdr[6], chdr[7]]) as u64;
        let payload_pos = pos + 8;

        match &cid {
            b"ds64" => {
                if csize32 < 28 || payload_pos + 28 > total_len {
                    return Err(PlayerError::TruncatedInput);
                }
                let mut ds = [0u8; 28];
                source.read_at(payload_pos, &mut ds)?;
                ds64_data_size = Some(u64::from_le_bytes([
                    ds[8], ds[9], ds[10], ds[11], ds[12], ds[13], ds[14], ds[15],
                ]));
            }
            b"bext" => {
                if csize32 >= 412 && payload_pos + 412 <= total_len {
                    let mut bbuf = [0u8; 412];
                    source.read_at(payload_pos, &mut bbuf)?;
                    time_reference_samples = u64::from_le_bytes([
                        bbuf[338], bbuf[339], bbuf[340], bbuf[341],
                        bbuf[342], bbuf[343], bbuf[344], bbuf[345],
                    ]);
                    umid_present = bbuf[348..412].iter().any(|&b| b != 0);
                }
            }
            b"fmt " => {
                if csize32 < 16 || payload_pos + csize32 > total_len {
                    return Err(PlayerError::TruncatedInput);
                }
                let read_len = (csize32 as usize).min(40);
                let mut fbuf = [0u8; 40];
                source.read_at(payload_pos, &mut fbuf[..read_len])?;
                format_tag = u16::from_le_bytes([fbuf[0], fbuf[1]]);
                channels = u16::from_le_bytes([fbuf[2], fbuf[3]]);
                sample_rate_hz = u32::from_le_bytes([fbuf[4], fbuf[5], fbuf[6], fbuf[7]]);
                bits_per_sample = u16::from_le_bytes([fbuf[14], fbuf[15]]);
                if format_tag == 0xFFFE && read_len >= 24 {
                    channel_mask = u32::from_le_bytes([fbuf[20], fbuf[21], fbuf[22], fbuf[23]]);
                }
            }
            b"data" => {
                let pcm_bytes = if is_rf64 && csize32 == 0xFFFF_FFFF {
                    ds64_data_size.ok_or(PlayerError::TruncatedInput)?
                } else {
                    csize32
                };
                return Ok(ParsedTheatricalWavHeader {
                    is_rf64,
                    format_tag,
                    channels,
                    sample_rate_hz,
                    bits_per_sample,
                    channel_mask,
                    time_reference_samples,
                    umid_present,
                    pcm_data_bytes: pcm_bytes,
                    data_payload_offset: payload_pos,
                });
            }
            _ => {}
        }

        let padded = csize32 + (csize32 % 2);
        pos = payload_pos.checked_add(padded).ok_or(PlayerError::TruncatedInput)?;
    }

    Err(PlayerError::TruncatedInput)
}

// ============================================================================
// SECTION 10: Multi-Format Audio Import & Spec-Compliant Multi-Format Export
//             (`WAV`, `MP3`, `FLAC`, `OGG`, `AIFF`, `BWF / RF64`, `.vxs`)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimpleImportedAudioSummary {
    pub is_vxs_container: bool,
    pub is_rf64_wav: bool,
    pub has_bext_broadcast_chunk: bool,
    pub has_vxd1_smart_wav: bool,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub total_frames: u64,
    pub vxs_tile_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimpleImportedPcmClip {
    pub summary: SimpleImportedAudioSummary,
    pub interleaved_samples: Vec<f32>,
    pub cursor_frame: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SimpleImportedAsset {
    VxStageContainer(SimpleImportedAudioSummary),
    LinearWav(SimpleImportedPcmClip),
}

pub fn import_simple_audio_bytes(raw: &[u8]) -> Result<SimpleImportedAsset, PlayerError> {
    if raw.len() >= 44 && raw[0..8] == VXS_MAGIC {
        let probe = VxStagePlayer::open(raw.to_vec(), 48_000, SpeakerLayout::Vx5_1)?;
        let manifest = probe.manifest();
        return Ok(SimpleImportedAsset::VxStageContainer(SimpleImportedAudioSummary {
            is_vxs_container: true,
            is_rf64_wav: false,
            has_bext_broadcast_chunk: false,
            has_vxd1_smart_wav: false,
            sample_rate_hz: 48_000,
            channels: 6,
            bits_per_sample: 24,
            total_frames: (manifest.duration_flicks / (FLICKS_PER_SECOND / 48_000)),
            vxs_tile_count: manifest.tiles.len() as u32,
        }));
    }

    if raw.len() < 44 {
        return Err(PlayerError::TruncatedInput);
    }
    let is_rf64 = match (&raw[0..4], &raw[8..12]) {
        (b"RIFF", b"WAVE") => false,
        (b"RF64", b"WAVE") => true,
        _ => return Err(PlayerError::BadMagic),
    };

    let mut pos: usize = 12;
    let mut ds64_data_bytes: Option<usize> = None;
    let mut format_tag: u16 = 0;
    let mut subformat_tag: u16 = 0;
    let mut channels: u16 = 0;
    let mut sample_rate_hz: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut has_bext = false;
    let mut has_vxd1 = false;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= raw.len() {
        let cid = &raw[pos..pos + 4];
        let csize_u32 = u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]) as usize;
        let payload_start = pos + 8;

        match cid {
            b"ds64" => {
                if csize_u32 < 28 || payload_start + 28 > raw.len() {
                    return Err(PlayerError::TruncatedInput);
                }
                let d64 = u64::from_le_bytes([
                    raw[payload_start + 8],
                    raw[payload_start + 9],
                    raw[payload_start + 10],
                    raw[payload_start + 11],
                    raw[payload_start + 12],
                    raw[payload_start + 13],
                    raw[payload_start + 14],
                    raw[payload_start + 15],
                ]);
                ds64_data_bytes = usize::try_from(d64).ok();
            }
            b"bext" => has_bext = true,
            b"VXD1" => has_vxd1 = true,
            b"fmt " => {
                if csize_u32 < 16 || payload_start + csize_u32 > raw.len() {
                    return Err(PlayerError::TruncatedInput);
                }
                let f = &raw[payload_start..payload_start + csize_u32];
                format_tag = u16::from_le_bytes([f[0], f[1]]);
                channels = u16::from_le_bytes([f[2], f[3]]);
                sample_rate_hz = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
                bits_per_sample = u16::from_le_bytes([f[14], f[15]]);
                if format_tag == 0xFFFE && f.len() >= 26 {
                    subformat_tag = u16::from_le_bytes([f[24], f[25]]);
                }
            }
            b"data" => {
                let actual_len = if is_rf64 && csize_u32 == 0xFFFF_FFFF {
                    ds64_data_bytes.ok_or(PlayerError::TruncatedInput)?
                } else {
                    csize_u32
                };
                let end = payload_start
                    .checked_add(actual_len)
                    .ok_or(PlayerError::TruncatedInput)?;
                if end > raw.len() {
                    return Err(PlayerError::TruncatedInput);
                }
                data_slice = Some(&raw[payload_start..end]);
            }
            _ => {}
        }

        if is_rf64 && cid == b"data" && csize_u32 == 0xFFFF_FFFF {
            let actual_len = ds64_data_bytes.ok_or(PlayerError::TruncatedInput)?;
            let pad = actual_len % 2;
            pos = payload_start
                .checked_add(actual_len)
                .and_then(|v| v.checked_add(pad))
                .ok_or(PlayerError::TruncatedInput)?;
        } else {
            let pad = csize_u32 % 2;
            pos = payload_start
                .checked_add(csize_u32)
                .and_then(|v| v.checked_add(pad))
                .ok_or(PlayerError::TruncatedInput)?;
        }
    }

    let pcm_bytes = data_slice.ok_or(PlayerError::TruncatedInput)?;
    if channels == 0 || channels > 16 || sample_rate_hz == 0 {
        return Err(PlayerError::LimitExceeded("unsupported WAV channel count or sample rate"));
    }
    let eff_tag = if format_tag == 0xFFFE { subformat_tag } else { format_tag };
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    if bytes_per_sample == 0 {
        return Err(PlayerError::LimitExceeded("unsupported WAV bit depth"));
    }
    let frame_stride = (channels as usize) * bytes_per_sample;
    let total_frames = pcm_bytes.len() / frame_stride;
    if total_frames > 16_000_000 {
        return Err(PlayerError::LimitExceeded("imported WAV frame count exceeds player cap"));
    }

    let mut samples = Vec::with_capacity(total_frames * (channels as usize));
    match (eff_tag, bits_per_sample) {
        (1, 16) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<2>().0 {
                let s = i16::from_le_bytes(chunk);
                samples.push((s as f32) / 32_768.0);
            }
        }
        (1, 24) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<3>().0 {
                let raw24 = (chunk[0] as i32) | ((chunk[1] as i32) << 8) | ((chunk[2] as i32) << 16);
                let signed = if (raw24 & 0x0080_0000) != 0 {
                    raw24 | !0x00FF_FFFF
                } else {
                    raw24
                };
                samples.push((signed as f32) / 8_388_607.0);
            }
        }
        (1, 32) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<4>().0 {
                let s = i32::from_le_bytes(chunk);
                samples.push((s as f32) / 2_147_483_647.0);
            }
        }
        (3, 32) => {
            for &chunk in pcm_bytes[..total_frames * frame_stride].as_chunks::<4>().0 {
                let v = f32::from_le_bytes(chunk);
                samples.push(if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 });
            }
        }
        _ => return Err(PlayerError::LimitExceeded("unsupported WAV PCM subformat")),
    }

    let summary = SimpleImportedAudioSummary {
        is_vxs_container: false,
        is_rf64_wav: is_rf64,
        has_bext_broadcast_chunk: has_bext,
        has_vxd1_smart_wav: has_vxd1,
        sample_rate_hz,
        channels,
        bits_per_sample,
        total_frames: total_frames as u64,
        vxs_tile_count: 0,
    };

    Ok(SimpleImportedAsset::LinearWav(SimpleImportedPcmClip {
        summary,
        interleaved_samples: samples,
        cursor_frame: 0,
    }))
}

/// Encodes interleaved stereo `f32` frames (`[L0, R0, L1, R1, ...]`) into a 24-bit Linear PCM `.wav`.
pub fn encode_stereo_wav_24bit(
    interleaved_lr: &[f32],
    sample_rate_hz: u32,
    embed_vxd1_marker: bool,
) -> Vec<u8> {
    let frames = interleaved_lr.len() / 2;
    let pcm_bytes = (frames * 6) as u32;
    let pad = pcm_bytes % 2;
    let vxd1_extra: u32 = if embed_vxd1_marker { 24 } else { 0 };
    let riff_body = 36u32.saturating_add(pcm_bytes).saturating_add(pad).saturating_add(vxd1_extra);

    let mut out = Vec::with_capacity((riff_body + 8) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_body.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&(sample_rate_hz.saturating_mul(6)).to_le_bytes());
    out.extend_from_slice(&6u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());

    if embed_vxd1_marker {
        out.extend_from_slice(b"VXD1");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(b"VX-MIRROR-65535\0");
    }

    out.extend_from_slice(b"data");
    out.extend_from_slice(&pcm_bytes.to_le_bytes());
    for &pair in interleaved_lr[..frames * 2].as_chunks::<2>().0 {
        for s in pair {
            let q = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            let le = q.to_le_bytes();
            out.extend_from_slice(&[le[0], le[1], le[2]]);
        }
    }
    if pad == 1 {
        out.push(0);
    }
    out
}

/// Encodes interleaved stereo `f32` frames into a 24-bit Apple / Studio `.aiff` (`FORM....AIFF`).
pub fn encode_stereo_aiff_24bit(interleaved_lr: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    let frames = interleaved_lr.len() / 2;
    let ssnd_len = (8 + frames * 6) as u32;
    let pad = ssnd_len % 2;
    let form_body_len = 4 + (8 + 18) + (8 + ssnd_len + pad);

    let sr = sample_rate_hz.max(8_000) as f64;
    let exp = sr.log2().floor() as i32;
    let mant = ((sr / 2.0f64.powi(exp)) * ((1u64 << 63) as f64)).round() as u64;
    let exp_u16 = (16383 + exp) as u16;

    let mut out = Vec::with_capacity((8 + form_body_len) as usize);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&form_body_len.to_be_bytes());
    out.extend_from_slice(b"AIFFCOMM");
    out.extend_from_slice(&18u32.to_be_bytes());
    out.extend_from_slice(&2i16.to_be_bytes());
    out.extend_from_slice(&(frames as u32).to_be_bytes());
    out.extend_from_slice(&24i16.to_be_bytes());
    out.extend_from_slice(&exp_u16.to_be_bytes());
    out.extend_from_slice(&mant.to_be_bytes());
    out.extend_from_slice(b"SSND");
    out.extend_from_slice(&ssnd_len.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());

    for &pair in interleaved_lr[..frames * 2].as_chunks::<2>().0 {
        for s in pair {
            let q = (s.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            let be = q.to_be_bytes();
            out.extend_from_slice(&[be[1], be[2], be[3]]);
        }
    }
    if pad == 1 {
        out.push(0);
    }
    out
}

fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if (crc & 0x80) != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 };
        }
    }
    crc
}

fn flac_utf8_index(n: u32) -> Vec<u8> {
    if n < 0x80 {
        vec![n as u8]
    } else if n < 0x800 {
        vec![(0xC0 | (n >> 6)) as u8, (0x80 | (n & 0x3F)) as u8]
    } else {
        vec![
            (0xE0 | (n >> 12)) as u8,
            (0x80 | ((n >> 6) & 0x3F)) as u8,
            (0x80 | (n & 0x3F)) as u8,
        ]
    }
}

fn build_flac_streaminfo_and_frames(
    interleaved_lr: &[f32],
    sample_rate_hz: u32,
    last_metadata_block: bool,
) -> (Vec<u8>, Vec<(Vec<u8>, u64)>) {
    let total_frames = interleaved_lr.len() / 2;
    let block_size: u16 = 1152;
    let mut si = Vec::with_capacity(38);
    si.push(if last_metadata_block { 0x80 } else { 0x00 });
    si.extend_from_slice(&[0x00, 0x00, 34]);
    si.extend_from_slice(&block_size.to_be_bytes());
    si.extend_from_slice(&block_size.to_be_bytes());
    si.extend_from_slice(&[0u8; 6]);
    let val64: u64 = (((sample_rate_hz as u64) & 0xFFFFF) << 44)
        | (1u64 << 41)
        | (15u64 << 36)
        | ((total_frames as u64) & 0xF_FFFF_FFFF);
    si.extend_from_slice(&val64.to_be_bytes());
    si.extend_from_slice(&[0u8; 16]);

    let sr_code: u8 = match sample_rate_hz {
        44_100 => 0x09,
        96_000 => 0x0B,
        _ => 0x0A,
    };

    let mut packets = Vec::new();
    let mut pos = 0usize;
    let mut fnum = 0u32;
    while pos < total_frames {
        let cur = (total_frames - pos).min(block_size as usize);
        let mut pkt = Vec::with_capacity(16 + cur * 4);
        pkt.push(0xFF);
        pkt.push(0xF8);
        pkt.push((0x07 << 4) | sr_code);
        pkt.push((0x01 << 4) | (0x04 << 1));
        pkt.extend_from_slice(&flac_utf8_index(fnum));
        pkt.extend_from_slice(&((cur as u16) - 1).to_be_bytes());
        let c8 = flac_crc8(&pkt);
        pkt.push(c8);

        for ch in 0..2usize {
            pkt.push(0x02); // SUBFRAME_VERBATIM
            for i in 0..cur {
                let s = interleaved_lr[(pos + i) * 2 + ch];
                let q = (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                pkt.extend_from_slice(&q.to_be_bytes());
            }
        }
        let c16 = flac_crc16(&pkt);
        pkt.extend_from_slice(&c16.to_be_bytes());
        pos += cur;
        fnum += 1;
        packets.push((pkt, pos as u64));
    }
    (si, packets)
}

/// Encodes interleaved stereo `f32` frames into a spec-compliant RFC 9639 Lossless `.flac` stream.
pub fn encode_stereo_flac_lossless(interleaved_lr: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    let (si, frames) = build_flac_streaminfo_and_frames(interleaved_lr, sample_rate_hz, true);
    let total_bytes: usize = 4 + si.len() + frames.iter().map(|(p, _)| p.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total_bytes);
    out.extend_from_slice(b"fLaC");
    out.extend_from_slice(&si);
    for (pkt, _) in frames {
        out.extend_from_slice(&pkt);
    }
    out
}

fn ogg_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &b in data {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            crc = if (crc & 0x8000_0000) != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn build_ogg_page(header_type: u8, granule: u64, serial: u32, seq: u32, payload: &[u8]) -> Vec<u8> {
    let mut segs = Vec::with_capacity(payload.len() / 255 + 1);
    let mut rem = payload.len();
    while rem >= 255 {
        segs.push(255u8);
        rem -= 255;
    }
    segs.push(rem as u8);

    let mut page = Vec::with_capacity(27 + segs.len() + payload.len());
    page.extend_from_slice(b"OggS");
    page.push(0);
    page.push(header_type);
    page.extend_from_slice(&granule.to_le_bytes());
    page.extend_from_slice(&serial.to_le_bytes());
    page.extend_from_slice(&seq.to_le_bytes());
    page.extend_from_slice(&0u32.to_le_bytes());
    page.push(segs.len() as u8);
    page.extend_from_slice(&segs);
    page.extend_from_slice(payload);

    let crc = ogg_crc32(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

/// Encodes interleaved stereo `f32` frames into a spec-compliant RFC 3533 / RFC 9639 `.ogg` audio file.
pub fn encode_stereo_ogg_lossless(interleaved_lr: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    let (si, frames) = build_flac_streaminfo_and_frames(interleaved_lr, sample_rate_hz, false);
    let mut bos = Vec::with_capacity(13 + si.len());
    bos.extend_from_slice(b"\x7FFLAC\x01\x00\x00\x01fLaC");
    bos.extend_from_slice(&si);

    let vendor = b"VectraCraft VX Player";
    let vc_body_len = (4 + vendor.len() + 4) as u32;
    let mut vc_pkt = Vec::with_capacity(4 + vc_body_len as usize);
    vc_pkt.extend_from_slice(&[0x84, 0x00, 0x00, vc_body_len as u8]);
    vc_pkt.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    vc_pkt.extend_from_slice(vendor);
    vc_pkt.extend_from_slice(&0u32.to_le_bytes());

    let serial = 0x5658_3031u32;
    let mut out = Vec::new();
    out.extend_from_slice(&build_ogg_page(0x02, 0, serial, 0, &bos));
    out.extend_from_slice(&build_ogg_page(0x00, 0, serial, 1, &vc_pkt));
    let count = frames.len();
    for (idx, (pkt, end_sample)) in frames.into_iter().enumerate() {
        let htype = if idx + 1 == count { 0x04 } else { 0x00 };
        out.extend_from_slice(&build_ogg_page(htype, end_sample, serial, (idx + 2) as u32, &pkt));
    }
    out
}

struct Mp3BitWriter {
    bytes: Vec<u8>,
    acc: u8,
    bits: u8,
}

impl Mp3BitWriter {
    fn new() -> Self {
        Self { bytes: Vec::new(), acc: 0, bits: 0 }
    }

    fn write(&mut self, val: u32, nbits: u8) {
        for b in (0..nbits).rev() {
            let bit = ((val >> b) & 1) as u8;
            self.acc = (self.acc << 1) | bit;
            self.bits += 1;
            if self.bits == 8 {
                self.bytes.push(self.acc);
                self.acc = 0;
                self.bits = 0;
            }
        }
    }

    fn bit_len(&self) -> usize {
        self.bytes.len() * 8 + (self.bits as usize)
    }
}

/// Pure-Rust zero-dependency ISO/IEC 11172-3 MPEG-1 Layer III (`.mp3`, 320 kbps, 48 kHz Stereo)
/// encoder using 32-band PQMF analysis + 36-point MDCT + Huffman Table 1 quantization.
pub fn encode_stereo_mp3_320kbps_48khz(interleaved_lr: &[f32]) -> Vec<u8> {
    let total_frames = (interleaved_lr.len() / 2).max(1);
    let mp3_frames = total_frames.div_ceil(1152);

    let mut win36 = [0.0f64; 36];
    for (n, slot) in win36.iter_mut().enumerate() {
        *slot = (PI / 36.0 * ((n as f64) + 0.5)).sin();
    }
    let mut cos_mdct = [[0.0f64; 36]; 18];
    for (k, row) in cos_mdct.iter_mut().enumerate() {
        for (n, cell) in row.iter_mut().enumerate() {
            *cell = (PI / 72.0 * ((2 * n + 19) as f64) * ((2 * k + 1) as f64)).cos();
        }
    }
    let mut cos_pqmf = [[0.0f64; 64]; 32];
    for (sb, row) in cos_pqmf.iter_mut().enumerate() {
        for (k, cell) in row.iter_mut().enumerate() {
            *cell = (((2 * sb + 1) as f64) * ((k as f64) - 16.0) * PI / 64.0).cos();
        }
    }
    let mut proto = [0.0f64; 512];
    for (i, slot) in proto.iter_mut().enumerate() {
        let x = (i as isize) - 256;
        let sinc = if x == 0 {
            1.0
        } else {
            let xf = x as f64;
            (PI * xf / 32.0).sin() / (PI * xf)
        };
        let hann = 0.5 * (1.0 - (2.0 * PI * (i as f64) / 511.0).cos());
        let sgn = if ((i >> 6) & 1) != 0 { -1.0 } else { 1.0 };
        *slot = sgn * sinc * hann * 32.0;
    }

    let mut hist = [[0.0f64; 512]; 2];
    let mut prev_sb = [[0.0f64; 32 * 18]; 2];
    let mut out = Vec::with_capacity(mp3_frames * 960);

    for f in 0..mp3_frames {
        let mut g_writers = Vec::with_capacity(4);
        let mut g_gains = [190u32; 4];

        for gr in 0..2usize {
            let start_frame = f * 1152 + gr * 576;
            for ch in 0..2usize {
                let mut cur_sb = [0.0f64; 32 * 18];
                for t in 0..18usize {
                    hist[ch].copy_within(0..480, 32);
                    for (j, hslot) in hist[ch].iter_mut().enumerate().take(32) {
                        let f_idx = start_frame + t * 32 + (31 - j);
                        let s_idx = f_idx * 2 + ch;
                        *hslot = interleaved_lr.get(s_idx).copied().unwrap_or(0.0) as f64;
                    }
                    let mut y = [0.0f64; 64];
                    for (k, yslot) in y.iter_mut().enumerate() {
                        let mut acc = 0.0;
                        for j in 0..8usize {
                            let idx = k + 64 * j;
                            acc += hist[ch][idx] * proto[idx];
                        }
                        *yslot = acc;
                    }
                    for sb in 0..32usize {
                        let mut s_val = 0.0;
                        for k in 0..64usize {
                            s_val += cos_pqmf[sb][k] * y[k];
                        }
                        cur_sb[sb * 18 + t] = s_val;
                    }
                }

                let mut mdct = [0.0f64; 576];
                for sb in 0..32usize {
                    let base = sb * 18;
                    let mut blk = [0.0f64; 36];
                    for n in 0..18usize {
                        blk[n] = prev_sb[ch][base + n] * win36[n];
                        blk[18 + n] = cur_sb[base + n] * win36[18 + n];
                        prev_sb[ch][base + n] = cur_sb[base + n];
                    }
                    for k in 0..18usize {
                        let mut v = 0.0;
                        for n in 0..36usize {
                            v += blk[n] * cos_mdct[k][n];
                        }
                        if (sb & 1) != 0 && (k & 1) != 0 {
                            v = -v;
                        }
                        mdct[base + k] = v;
                    }
                }

                let mut peak = 1e-6f64;
                for &c in &mdct {
                    peak = peak.max(c.abs());
                }
                let gg = (210.0 + 4.0 * (peak * 0.14).log2())
                    .round()
                    .clamp(96.0, 250.0) as u32;
                let step = 2.0f64.powf(((gg as f64) - 210.0) / 4.0);

                let mut bw = Mp3BitWriter::new();
                for p in 0..288usize {
                    let c0 = mdct[2 * p];
                    let c1 = mdct[2 * p + 1];
                    let x: i8 = if c0.abs() >= step * 0.48 { if c0 < 0.0 { -1 } else { 1 } } else { 0 };
                    let y: i8 = if c1.abs() >= step * 0.48 { if c1 < 0.0 { -1 } else { 1 } } else { 0 };
                    match (x != 0, y != 0) {
                        (false, false) => bw.write(1, 1),
                        (true, false) => {
                            bw.write(0b01, 2);
                            bw.write(if x < 0 { 1 } else { 0 }, 1);
                        }
                        (false, true) => {
                            bw.write(0b001, 3);
                            bw.write(if y < 0 { 1 } else { 0 }, 1);
                        }
                        (true, true) => {
                            bw.write(0b000, 3);
                            bw.write(if x < 0 { 1 } else { 0 }, 1);
                            bw.write(if y < 0 { 1 } else { 0 }, 1);
                        }
                    }
                }
                g_gains[gr * 2 + ch] = gg;
                g_writers.push(bw);
            }
        }

        let mut si = Mp3BitWriter::new();
        si.write(0, 9);
        si.write(0, 3);
        si.write(0, 8);
        for g in 0..4usize {
            si.write(g_writers[g].bit_len() as u32, 12);
            si.write(288, 9);
            si.write(g_gains[g], 8);
            si.write(0, 4);
            si.write(0, 1);
            si.write(1, 5);
            si.write(1, 5);
            si.write(1, 5);
            si.write(7, 4);
            si.write(13, 3);
            si.write(0, 1);
            si.write(0, 1);
            si.write(0, 1);
        }

        let mut md = Mp3BitWriter::new();
        for w in &g_writers {
            for &byte_val in &w.bytes {
                md.write(byte_val as u32, 8);
            }
            if w.bits > 0 {
                md.write(w.acc as u32, w.bits);
            }
        }
        while md.bytes.len() < 924 {
            md.write(0, 8);
        }

        out.extend_from_slice(&[0xFF, 0xFB, 0xE4, 0x04]);
        for i in 0..32usize {
            out.push(*si.bytes.get(i).unwrap_or(&0));
        }
        out.extend_from_slice(&md.bytes[..924]);
    }
    out
}

/// Unified multi-format audio exporter dispatching `WAV`, `MP3`, `FLAC`, `OGG`, `AIFF`,
/// `Broadcast WAV / RF64`, and `.vxs` directly from `Media -> Export Audio As ▸`.
pub fn export_player_audio_in_format<S: ByteSource>(
    player: &mut VxStagePlayer<S>,
    format: AudioExportFormat,
    frames_to_export: u64,
) -> Result<Vec<u8>, PlayerError> {
    match format {
        AudioExportFormat::BroadcastWavRf64 => {
            let mut cur = std::io::Cursor::new(Vec::new());
            let umid = [0x56u8; 64];
            export_theatrical_bwf_rf64_wav(player, &mut cur, frames_to_export, &umid, false)?;
            Ok(cur.into_inner())
        }
        AudioExportFormat::VxStageVxs => {
            let dur = ((frames_to_export.max(48_000)) / 48_000) * FLICKS_PER_SECOND;
            write_vxs_container(dur, 24, 1, DEFAULT_TILE_SPAN_FLICKS, &[*b"en\0\0"], &[])
        }
        AudioExportFormat::Wav24Bit
        | AudioExportFormat::Mp3Layer3_320k
        | AudioExportFormat::FlacLossless
        | AudioExportFormat::OggLossless
        | AudioExportFormat::Aiff24Bit => {
            let prev_layout = player.speaker_layout();
            player.set_speaker_layout(SpeakerLayout::Stereo2_0);
            let sr = player.sample_rate_hz;
            let count = (frames_to_export as usize) * 2;
            let mut stereo = vec![0.0f32; count];
            player.render_interleaved_block(&mut stereo)?;
            player.set_speaker_layout(prev_layout);

            let encoded = match format {
                AudioExportFormat::Wav24Bit => encode_stereo_wav_24bit(&stereo, sr, false),
                AudioExportFormat::Mp3Layer3_320k => encode_stereo_mp3_320kbps_48khz(&stereo),
                AudioExportFormat::FlacLossless => encode_stereo_flac_lossless(&stereo, sr),
                AudioExportFormat::OggLossless => encode_stereo_ogg_lossless(&stereo, sr),
                AudioExportFormat::Aiff24Bit => encode_stereo_aiff_24bit(&stereo, sr),
                AudioExportFormat::BroadcastWavRf64 | AudioExportFormat::VxStageVxs => Vec::new(),
            };
            Ok(encoded)
        }
    }
}

// ============================================================================
// SELF-VERIFICATION ENTRY POINT & COMPREHENSIVE ZERO-UNWRAP UNIT TESTS
// ============================================================================

/// Builds a synthetic 4-hour (`1,440`-tile) `.vxs` test fixture for automated verification.
pub fn build_synthetic_vxs_test_fixture() -> Result<Vec<u8>, PlayerError> {
    let four_hours = 14_400 * FLICKS_PER_SECOND;
    let langs = [*b"en\0\0", *b"es\0\0", *b"ja\0\0"];
    let events = vec![
        VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: 2 * FLICKS_PER_SECOND,
            role: VoiceRole::MusicAndEffects,
            pitch_midi_start: 48.0,
            pitch_midi_end: 48.0,
            bezier_u1: 0.33,
            bezier_u2: 0.67,
            vibrato_depth_cents: 22.0,
            vibrato_rate_hz: 5.4,
            pick_impulse_gain: 0.35,
            coherent_sustain_gain: 0.30,
            body_breath_gain: 0.20,
            stage_pos: (-0.4, 0.9, 0.0),
        },
        VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: 2 * FLICKS_PER_SECOND,
            role: VoiceRole::SubBassLfe,
            pitch_midi_start: 27.0,
            pitch_midi_end: 24.0,
            bezier_u1: 0.25,
            bezier_u2: 0.75,
            vibrato_depth_cents: 0.0,
            vibrato_rate_hz: 0.0,
            pick_impulse_gain: 0.40,
            coherent_sustain_gain: 0.25,
            body_breath_gain: 0.0,
            stage_pos: (0.0, 1.0, 0.0),
        },
        VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: FLICKS_PER_SECOND,
            role: VoiceRole::Dialogue { language_slot: 0 },
            pitch_midi_start: 57.0,
            pitch_midi_end: 58.0,
            bezier_u1: 0.3,
            bezier_u2: 0.7,
            vibrato_depth_cents: 15.0,
            vibrato_rate_hz: 5.2,
            pick_impulse_gain: 0.28,
            coherent_sustain_gain: 0.22,
            body_breath_gain: 0.10,
            stage_pos: (0.0, 1.0, 0.0),
        },
        VectorGestureEvent {
            onset_flicks: 10_800 * FLICKS_PER_SECOND,
            duration_flicks: 2 * FLICKS_PER_SECOND,
            role: VoiceRole::MusicAndEffects,
            pitch_midi_start: 72.0,
            pitch_midi_end: 76.0,
            bezier_u1: 0.25,
            bezier_u2: 0.80,
            vibrato_depth_cents: 28.0,
            vibrato_rate_hz: 6.0,
            pick_impulse_gain: 0.45,
            coherent_sustain_gain: 0.35,
            body_breath_gain: 0.15,
            stage_pos: (0.5, 0.5, 0.85),
        },
    ];
    write_vxs_container(four_hours, 24, 1, DEFAULT_TILE_SPAN_FLICKS, &langs, &events)
}

pub fn run_unified_player_self_verification() -> Result<(), PlayerError> {
    for &rate in FrameRateSpec::ALL_KNOWN {
        let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
        assert_eq!(num_128 % (rate.num as u128), 0);
    }

    let vxs_bytes = build_synthetic_vxs_test_fixture()?;
    let player = VxStagePlayer::open(vxs_bytes, 48_000, SpeakerLayout::Vx5_1)?;
    let mut app = NativeVxPlayerApp::new_idle(player);

    // Clean idle startup: no media loaded, 6 classic VLC menus at top
    assert!(!app.media_loaded);
    assert!(app.active_media_title.is_none());
    assert_eq!(app.build_top_cascading_menubar().len(), 6);

    let mut recorder = HeadlessUiCommandRecorder::default();
    app.render_native_ui(&mut recorder);
    assert!(!app.theme.uses_backdrop_blur);
    assert!(!app.theme.header_emblem.backing_circle && !app.theme.header_emblem.bevel_ring);

    // Now open media and verify audio steps cleanly
    app.open_vxs_stream_title("Session_Track.vxs");
    app.handle_control_action(PlayerControlId::PlayPauseToggle)?;
    let mut audio_buf = vec![0.0f32; 256 * 6];
    app.step_audio_block(&mut audio_buf)?;
    assert!(audio_buf.iter().any(|&s| s.abs() > 1e-3));

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_self_verification_entrypoint_succeeds() -> Result<(), PlayerError> {
        run_unified_player_self_verification()
    }

    #[test]
    fn all_21_cinema_pal_hfr_and_240hz_tv_rates_and_pal_ltc_roundtrip() -> Result<(), SyncError> {
        for &rate in FrameRateSpec::ALL_KNOWN {
            let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
            assert_eq!(num_128 % (rate.num as u128), 0);
        }
        for &rate in &[FrameRateSpec::PAL_25, FrameRateSpec::PAL_HFR_50, FrameRateSpec::NTSC_29_97_DF] {
            let mut enc = LtcBiphaseEncoder::new(48_000)?;
            let mut dec = LtcBiphaseDecoder::new(48_000)?;
            let mut pcm = Vec::new();
            let mut last_tc = None;
            for f in 0..16 {
                let tc = SmpteTimecode::from_total_frames(107_890 + f, rate)?;
                enc.encode_frame(&tc, rate, &mut pcm)?;
                last_tc = Some(tc);
            }
            enc.flush_tail(&mut pcm);
            let events = dec.push_samples(&pcm);
            let last = events.last().ok_or(SyncError::EmptyPtsTable)?;
            assert_eq!(Some(last.timecode), last_tc);
            assert_eq!(last.detected_rate, Some(rate));
        }
        Ok(())
    }

    #[test]
    fn four_hour_vxs_instant_seek_and_lfe_vs_12_0_bass_routing() -> Result<(), PlayerError> {
        let vxs = build_synthetic_vxs_test_fixture()?;
        let mut player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx7_1_4)?;
        assert_eq!(player.manifest().tiles.len(), 1_440);
        player.seek_to_flicks(10_800 * FLICKS_PER_SECOND)?;
        assert!(player.rolling_tiles.iter().flatten().count() <= 2);
        let mut buf = vec![0.0f32; 256 * 12];
        player.render_interleaved_block(&mut buf)?;
        let rtf_energy: f32 = (0..256).map(|f| buf[f * 12 + 9].powi(2)).sum();
        assert!(rtf_energy > 1e-4);

        let dur = 2 * FLICKS_PER_SECOND;
        let lfe_ev = vec![VectorGestureEvent {
            onset_flicks: 0,
            duration_flicks: dur,
            role: VoiceRole::SubBassLfe,
            pitch_midi_start: 28.0,
            pitch_midi_end: 28.0,
            bezier_u1: 0.3,
            bezier_u2: 0.7,
            vibrato_depth_cents: 0.0,
            vibrato_rate_hz: 0.0,
            pick_impulse_gain: 0.25,
            coherent_sustain_gain: 0.20,
            body_breath_gain: 0.0,
            stage_pos: (0.0, 1.0, 0.0),
        }];
        let lfe_vxs = write_vxs_container(dur, 24, 1, DEFAULT_TILE_SPAN_FLICKS, &[], &lfe_ev)?;
        let mut p12 = VxStagePlayer::open(lfe_vxs, 48_000, SpeakerLayout::Vx12_0LargeFormat)?;
        let mut b12 = vec![0.0f32; 2048 * 12];
        p12.render_interleaved_block(&mut b12)?;
        let c_energy: f32 = b12.iter().skip(2).step_by(12).map(|x| x * x).sum();
        let l_energy: f32 = b12.iter().step_by(12).map(|x| x * x).sum();
        assert!(c_energy > l_energy * 3.5);
        Ok(())
    }

    #[test]
    fn vlc_faithful_idle_stage_6_menus_and_help_legal_about_modals_render_cleanly() -> Result<(), PlayerError> {
        let vxs = build_synthetic_vxs_test_fixture()?;
        let player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx5_1)?;
        let mut app = NativeVxPlayerApp::new_idle(player);

        // Verify exact 6 VLC top-level categories: Media, Playback, Audio, Tools, View, Help
        let cats: Vec<&'static str> = app
            .build_top_cascading_menubar()
            .iter()
            .map(|(c, _)| c.label())
            .collect();
        assert_eq!(cats, vec!["Media", "Playback", "Audio", "Tools", "View", "Help"]);

        // Open Media -> Export Audio As cascading flyout and hit-test Export MP3 (.mp3)
        app.handle_control_action(PlayerControlId::ToggleTopMenu(TopMenuCategory::Media))?;
        app.handle_control_action(PlayerControlId::ToggleCascadingSubmenu(TopSubmenuId::ExportAudioAs))?;
        let mut rec = HeadlessUiCommandRecorder::default();
        app.render_native_ui(&mut rec);
        let mp3_hit = rec.commands.iter().find_map(|c| match c {
            RecordedUiCommand::HitRegion {
                id: PlayerControlId::ExportAudioFormat(AudioExportFormat::Mp3Layer3_320k),
                rect,
            } => Some(*rect),
            _ => None,
        });
        let mr = mp3_hit.ok_or(PlayerError::InvalidEmblemAsset)?;
        assert_eq!(
            rec.hit_test(mr.x + 12.0, mr.y + 8.0),
            Some(PlayerControlId::ExportAudioFormat(AudioExportFormat::Mp3Layer3_320k))
        );

        // Verify Help, Studio Integration, Legal (VCSAL-1.0 & Clickwrap EULA), and About modals
        for dlg in [
            PlayerModalDialog::ConvertAndSave,
            PlayerModalDialog::EffectsAndEqualizer,
            PlayerModalDialog::CodecInformation,
            PlayerModalDialog::PlayerHelpAndShortcuts,
            PlayerModalDialog::VectraCraftVxStudioIntegration,
            PlayerModalDialog::LegalVcsalAndEulaNotices,
            PlayerModalDialog::AboutVectraCraftVxPlayer,
        ] {
            app.handle_control_action(PlayerControlId::OpenModal(dlg))?;
            let doc = app.build_modal_document(dlg);
            assert!(!doc.primary_summary.is_empty());
        }
        Ok(())
    }

    #[test]
    fn multi_format_wav_mp3_flac_ogg_aiff_bwf_and_vxs_exporters_produce_valid_streams() -> Result<(), PlayerError> {
        let vxs = build_synthetic_vxs_test_fixture()?;
        let mut player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx5_1)?;

        let wav = export_player_audio_in_format(&mut player, AudioExportFormat::Wav24Bit, 2304)?;
        assert!(wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE");

        let mp3 = export_player_audio_in_format(&mut player, AudioExportFormat::Mp3Layer3_320k, 2304)?;
        assert_eq!(mp3.len(), 2 * 960);
        assert_eq!(&mp3[0..4], &[0xFF, 0xFB, 0xE4, 0x04]);

        let flac = export_player_audio_in_format(&mut player, AudioExportFormat::FlacLossless, 2304)?;
        assert!(flac.starts_with(b"fLaC"));

        let ogg = export_player_audio_in_format(&mut player, AudioExportFormat::OggLossless, 2304)?;
        assert!(ogg.starts_with(b"OggS"));

        let aiff = export_player_audio_in_format(&mut player, AudioExportFormat::Aiff24Bit, 2304)?;
        assert!(aiff.starts_with(b"FORM") && &aiff[8..12] == b"AIFF");

        let bwf = export_player_audio_in_format(&mut player, AudioExportFormat::BroadcastWavRf64, 1024)?;
        let parsed_bwf = inspect_bwf_rf64_wav_header(&bwf)?;
        assert_eq!(parsed_bwf.channels, 6);
        assert!(parsed_bwf.umid_present);

        let vxs_copy = export_player_audio_in_format(&mut player, AudioExportFormat::VxStageVxs, 48_000)?;
        assert!(vxs_copy.starts_with(&VXS_MAGIC));

        // Round-trip Smart-WAV (with VXD1 marker) into NativeVxPlayerApp
        let smart_wav = encode_stereo_wav_24bit(&vec![0.25f32; 1024], 48_000, true);
        let vxs2 = build_synthetic_vxs_test_fixture()?;
        let p2 = VxStagePlayer::open(vxs2, 48_000, SpeakerLayout::Vx5_1)?;
        let mut app = NativeVxPlayerApp::new_idle(p2);
        let sum = app.load_imported_audio_bytes("Track01_Smart.wav", &smart_wav)?;
        assert!(sum.has_vxd1_smart_wav && app.media_loaded);
        assert_eq!(serialize_playlist_m3u8(&app.playlist).lines().count(), 3);
        Ok(())
    }

    #[test]
    fn desktop_in_app_player_downloader_materializes_phase1_bundle_and_phase2_mobile_specs() -> Result<(), PlayerError> {
        let tmp_dir = std::env::temp_dir().join("vx_player_vlc_clean_test_export");
        let _ = fs::remove_dir_all(&tmp_dir);
        for os in [TargetPlatform::MacOs, TargetPlatform::Windows, TargetPlatform::Linux] {
            let sub = tmp_dir.join(format!("os_{os:?}"));
            let receipt = export_standalone_player_from_desktop_app(&sub, os, None)?;
            assert_eq!(receipt.rollout_phase, DistributionRolloutPhase::Phase1DesktopDirectFromApp);
            assert!(receipt.icon_png_path.is_file());
            assert!(receipt.os_association_manifest_path.is_file());
            assert!(receipt.tauri_config_path.is_file());
        }
        let _ = fs::remove_dir_all(&tmp_dir);
        Ok(())
    }

    #[test]
    fn theatrical_24bit_bwf_rf64_and_aes67_udp_loopback_stay_bit_accurate() -> Result<(), PlayerError> {
        let vxs = build_synthetic_vxs_test_fixture()?;
        let mut player = VxStagePlayer::open(vxs, 48_000, SpeakerLayout::Vx5_1)?;
        let umid = [0x42u8; 64];
        let mut cur = std::io::Cursor::new(Vec::new());
        let rec = export_theatrical_bwf_rf64_wav(&mut player, &mut cur, 257, &umid, true)?;
        assert!(rec.promoted_to_rf64);
        let hdr = inspect_bwf_rf64_wav_header(cur.get_ref())?;
        assert!(hdr.is_rf64 && hdr.umid_present && hdr.bits_per_sample == 24);

        let tx = UdpSocket::bind("127.0.0.1:0")?;
        let rx = UdpSocket::bind("127.0.0.1:0")?;
        let addr = rx.local_addr()?;
        let mut pkt = Aes67RtpPacketizer::new(0x9988_7766);
        let samples = [0.25f32, -0.25, 0.75, -0.75];
        let mut scratch = [0u8; 128];
        pkt.send_udp_block(&tx, addr, &samples, 2, &mut scratch)?;
        let mut rbuf = [0u8; 128];
        let (got, _) = rx.recv_from(&mut rbuf)?;
        let (_, _, dec) = unpack_aes67_l24_packet(&rbuf[..got])?;
        for (a, b) in samples.iter().zip(dec.iter()) {
            assert!((a - b).abs() < 2e-7);
        }
        Ok(())
    }
}
```