# `craft-libs` & ArtCraft Maintenance Guide

SpectraCraft uses crates from [`storytold/craft-libs`](https://github.com/storytold/craft-libs) through explicit, non-floating Git pins and a single thin compatibility module so upstream updates are deliberate, diffable, and low-risk.

---

## 1. Current Pinned Dependencies

Declared in root `Cargo.toml` under `[workspace.dependencies]` (inherited by `spectracraft-mono/Cargo.toml`, and allowed in both `spectracraft-mono/deny.toml` and root `deny.toml` under `[sources].allow-git`):

```toml
craft-atomic    = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
craft-docx      = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
craft-midi      = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913", default-features = false }
craft-pdf       = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913", default-features = false }
craft-settings  = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
craft-wordmodel = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
```

- **Never track a floating branch** (`branch = "main"` is forbidden).
- **Strict GPUI Framework Guardrail**: Never link `craft-ui`, `craft-ui-*`, `craft-window`, or any `features = ["ui"]` from `craft-libs` (upstream `craft-ui` targets `egui`/`eframe`). SpectraCraft's sole native desktop (`apps/spectracraft-gpui`) stays 100% on Zed's **GPUI**.
- `storytold/craft-libs` does not currently publish semver Git tags; therefore pins use an explicit commit `rev`. Once release tags exist (e.g. `v0.1.0`), replace `rev = "..."` with `tag = "v0.1.0"`.
- Builds never auto-update `craft-libs` and never fail merely because a newer tag or commit exists upstream.

---

## 2. Thin Compatibility Isolation Surfaces (`report_export.rs` & `settings_store.rs`)

All direct calls into `craft-libs` crates are isolated inside two thin internal wrapper modules:
- **`spectracraft-mono/src/report_export.rs`** — isolates `craft_pdf`, `craft_atomic`, `craft_wordmodel` + `craft_docx` (feature `docx`), and `craft_midi`.
- **`spectracraft-mono/src/settings_store.rs`** — isolates `craft_settings` (local, versioned, uncommitted `config.toml` that preserves unknown ArtCraft suite keys).

No other SpectraCraft module imports `craft_pdf`, `craft_atomic`, `craft_wordmodel`, `craft_docx`, `craft_midi`, or `craft_settings`.

### Exact Upstream Symbols Currently Consumed

| Crate | Wrapper Module | Symbols Consumed |
| --- | --- | --- |
| `craft-pdf` (`default-features = false`) | `report_export.rs` | `craft_pdf::classic::Writer::{with_capacity, object, stream, finish}`, `craft_pdf::classic::Error` |
| `craft-atomic` | `report_export.rs` | `craft_atomic::{atomic_write, write_new}` |
| `craft-wordmodel` (default feature `docx`) | `report_export.rs` | `craft_wordmodel::{Document, CoreProps, Block, Paragraph, ParaProps, CharProps, Rgb, TextColor, Table, Row, Cell, para_block}` |
| `craft-docx` (default feature `docx`) | `report_export.rs` | `craft_docx::{set_application_name, write, read, DocxError}` |
| `craft-midi` (`default-features = false`) | `report_export.rs` | `craft_midi::{PPQ, Smf, SmfTrack, Sequence, Note, write_smf, read_smf}` |
| `craft-settings` | `settings_store.rs` | `craft_settings::{Settings, Location, SettingsStore, DocumentMut, MigrateError}` |

If a future `craft-libs` release changes any of these signatures, only `report_export.rs` or `settings_store.rs` needs to be adapted; the blind report analyzer (`technical_report.rs`), Stage 1 dry physics (`string_state.rs`, `reperform.rs`), pipeline (`pipeline.rs`), native GPUI desktop (`apps/spectracraft-gpui`), and CLI (`spectracraft-qa.rs`) remain untouched.

---

## 3. Manual Update-Check & Pin-Bump Procedure

### Step 1 — Check Current Pins & Compare Against Upstream (Launch or CLI)

On startup (opt-in via `settings.updates.check_on_launch` in local `config.toml`), SpectraCraft runs a non-blocking background update check for pinned `craft-libs` crates and direct `Cargo.toml` dependencies. Mutating update actions acquire an exclusive `.spectracraft-update.lock` and execute all Cargo resolution, fetches, and verification gates inside an isolated temporary staging workspace with explicit subprocess timeouts before atomically publishing manifests to the live workspace:
1. **`Update now`** — stages explicit pin bumps in an isolated temporary workspace, runs `cargo update`, and requires both the mandatory 10-second 20 Hz–20 kHz sweep test and Rust library unit suite to pass before atomically publishing `Cargo.toml` / `Cargo.lock` (if live publish fails partway, restores pre-update snapshots and verifies SHA-256 bytes before reporting `rolled_back: true`).
2. **`Download and update later`** — resolves and fetches the selected target's lockfile and crate sources inside isolated staging (without mutating live manifests) and persists a structured `StagedTarget { pin, kind, display_label }` for subsequent confirmation.
3. **`Not now`** — does nothing and remembers dismissal for the session/version until next launch or a newer release.

---

### Optional `bench` Feature Advisory Review (`RUSTSEC-2026-0429` Historical / `zip = 9.9.0`)

- `zip = "=9.9.0"` (upgraded from historical `=2.4.2` during `F16`) is strictly an optional dependency behind `--features bench` (never compiled into default CLI, QA, native desktop, or Tauri 2 builds).
- Historical `RUSTSEC-2026-0429` affected `ZipArchive::extract`, which SpectraCraft **never calls** (`spectracraft-mono/src/bench.rs` only streams individual allowlisted WAV entries in memory).
- Defense-in-depth bounds enforced in `spectracraft-mono/src/bench.rs`: `MAX_ARCHIVE_ENTRIES = 4096`, per-entry `Read::take(64 MiB)`, shared cumulative archive budget `256 MiB`, and strict rejection of absolute/parent-traversal paths.

From the CLI, run the read-only informational checker (never modifies files or fails builds):

```sh
# Offline summary of current pins, consumed symbols, and shared ArtCraft crates:
./target/release/spectracraft-qa check-craft-libs
./target/release/spectracraft-qa update-check .

# Online comparison against storytold/craft-libs tags/main HEAD and direct Cargo.toml crates:
./target/release/spectracraft-qa check-craft-libs --online
./target/release/spectracraft-qa update-check . --online
```

Or query upstream directly with Git:

```sh
git ls-remote --tags --heads https://github.com/storytold/craft-libs.git
```

### Step 2 — Deliberate Pin Bump

1. Diff upstream changes for the exact consumed symbols listed in Section 2 (`crates/pdf/src/classic.rs`, `crates/atomic/src/lib.rs`, `crates/wordmodel/src/`, `crates/docx/src/`, `crates/midi/src/`, `crates/settings/src/lib.rs`).
2. Update the explicit `tag = "vX.Y.Z"` (or `rev = "<commit>"`) for `craft-pdf`, `craft-atomic`, `craft-wordmodel`, `craft-docx`, `craft-midi`, and `craft-settings` in root `Cargo.toml` (`[workspace.dependencies]`, plus `src-tauri/Cargo.toml`) and update `CRAFT_LIBS_PIN_KIND` / `CRAFT_LIBS_PIN` in `spectracraft-mono/src/report_export.rs`.
3. Refresh the lockfile deliberately:
   ```sh
   cargo update -p craft-pdf -p craft-atomic -p craft-wordmodel -p craft-docx -p craft-midi -p craft-settings
   ```
4. If an upstream API changed, update only `spectracraft-mono/src/report_export.rs` or `spectracraft-mono/src/settings_store.rs`. Do not touch Stage 1 dry physics (`string_state.rs`, `reperform.rs`, `cue_passes.rs`).

### Step 3 — Mandatory Verification Gate (Must Pass 100%)

Every `craft-libs` pin bump must pass **all** checks below before merging:

```sh
# 1. Release build + refresh source fingerprint inventory
cargo build --release --locked
./target/release/spectracraft-qa source-inventory spectracraft-mono > spectracraft-mono/SOURCE-SHA256.json
./target/release/spectracraft-qa verify-source spectracraft-mono spectracraft-mono/SOURCE-SHA256.json

# 2. Mandatory 10-second 20 Hz–20 kHz sine sweep report, viewer plot, and export test
cargo test --locked --release -p spectracraft-mono --test technical_report_sweep -- --nocapture

# 3. Full Rust library + integration suites & lint
cargo test --locked -p spectracraft-mono --lib
cargo clippy --locked --lib --bins --tests

# 4. Native GPUI desktop check & tests
cargo check --locked -p spectracraft-gpui
cargo test --locked -p spectracraft-gpui
```

Finally, verify in the native GPUI desktop workstation (`apps/spectracraft-gpui`) that waveform/spectrogram tiles, PDF export (`craft-pdf`), DOCX export (`craft-docx`), and Markdown fallback remain readable.

---

## 4. Shared ArtCraft Integration Points

If SpectraCraft later shares document models, timelines, preferences, or desktop widgets with other ArtCraft applications (**PhotoCraft**, **FilmCraft**, **DeckCraft**, etc.), adopt the shared crates in `storytold/craft-libs` instead of duplicating types:

| Shared Crate | Domain | Current Status | Integration Guidance |
| --- | --- | --- | --- |
| `craft-pdf` | Dark-mode PDF white papers & embedded plots | **Active** (`report_export.rs`) | Keep all calls behind `report_export.rs`. |
| `craft-atomic` | Crash-safe atomic file writes | **Active** (`report_export.rs`) | Route all WAV/JSON/PDF/DOCX/MIDI/MD writes through `report_export::atomic_write_bytes`. |
| `craft-wordmodel` | Shared structured document model | **Active** (`report_export.rs`, feature `docx`) | Builds structured headings, metadata, and tables for native OOXML `.docx` reports. |
| `craft-docx` | Word (`.docx`) export | **Active** (`report_export.rs`, feature `docx`) | Exports OOXML `.docx` white papers natively; minimal `--no-default-features` C-ABI builds keep Markdown fallback. |
| `craft-midi` | Standard MIDI File (960-PPQ SMF) cues | **Active** (`report_export.rs`) | Emits sample-accurate SMF Format-1 `cues-markers.mid` files in DAW interchange bundles. |
| `craft-timeline` | Shared timeline tracks, clips, markers | Stable future integration point | Adopt headless models only (never `features = ["ui"]`) if SpectraCraft expands into multi-clip timelines. |
| `craft-ui` | Shared ArtCraft desktop widgets & theme | **Excluded** (native desktop uses GPUI) | Strictly keep desktop UI on Zed **GPUI** (`apps/spectracraft-gpui`); never link `craft-ui*`, `craft-window`, or `egui`/`eframe`. |
| `craft-settings` | Cross-app settings, preferences & `PresetFolder` | **Active** (`settings_store.rs`) | Stores local uncommitted `config.toml` (`SettingsStore` schema v2 with `WorkspacePrefs` & `ReconstructDefaults`) and named Stage 1 JSON presets via `craft_settings::presets::PresetFolder` (`<settings_dir>/presets/reconstruct/`). |
| `craft-audio` / `craft-audio-dsp` | Shared audio container / utility DSP | Evaluate selectively | Never replace or alter SpectraCraft Stage 1 dry physics invariants. |
| `craft-time` / `craft-tracked` / `craft-geom` | Generic rational time, dirty-tracking, 2D primitives | Inspected (`e9331148...`, Checkpoint8, Checkpoint9 & `record_revision: 16`) — not linked | Not added to `Cargo.toml` during Checkpoint8/Checkpoint9/`rev 16` so `Cargo.lock` (`abca9566...`) and `src-tauri/Cargo.lock` (`95da492d...`) stay byte-identical; SpectraCraft sample-frame indices (`u64` / `SampleRange`), `SessionEpoch` CAS, and revision-bound `ArtifactMeasurement` + `bridge.get_or_request_measurement` + `AppSession` (`metrics.rs`, `inspector.rs`, `app.rs`) were reused directly for 6-stage pitch lineage without introducing parallel caches or `craft-libs` F0 crates (`docs/checkpoints/checkpoint9/RESEARCH_AND_ARTCRAFT_DECISIONS.md`). |
| `storytold/craft-anything` (`43e0021289ee69ab641e5c24d32f6e13f21a1102`) | Binary/format reverse-engineering & `egui` desktop (`crates/{ai,analysis,disasm,engine,engines,evidence,formats,js,mcp,platform,setup,testkit,ui-egui}`) | Inspected (`SC-CRAFT-01`, Checkpoint8, Checkpoint9 & `record_revision: 16`) — **Excluded** | Targets general binary disassembly/format inspection + `egui-wgpu` UI; zero crates imported into SpectraCraft's single-source audio DSP core or Zed GPUI desktop. |

---

## 5. Transitive Maintenance & Yanked Dependency Trace (2026-12-02; Live CI Re-Confirmed 2026-12-04)

`cargo-deny 0.22.2` (invoked with top-level `--config deny.toml` / `--config spectracraft-mono/deny.toml` before `check`, since `-c` is `--color` in `cargo-deny >= 0.20`), checked against RustSec `advisory-db` (`https://github.com/RustSec/advisory-db`, local cache `advisory-db-3157b0e258782691`) at commit `9f3c50ad6a9b0dd1c74c5a15e16df52c7e29604c` (`2026-12-02 10:17:49 +0100`) and re-confirmed live in GitHub Actions Run `47316889862` (`Job 144986119217` on commit `5e4142b443ac96c341968dac20456bc62b135969` after splitting the 3 independent `cargo-deny` steps in `.github/workflows/desktop-ci.yml`), reports **`bans ok, licenses ok, sources ok` (`exit 0` for non-advisory gates: `0` `error[wildcard]`, `0` disallowed sources/licenses)**, **no matching vulnerability advisories detected in the checked graph (`0` `error[vulnerability]`)**, and **`0` yanked crates (`warning[yanked]`)** across all three dependency graphs (`Cargo.toml --workspace`, `spectracraft-mono/Cargo.toml --all-features`, and `src-tauri/Cargo.toml`). Exact locked `version = "=0.1.0"` / `version = "=0.2.2"` constraints are declared alongside the unchanged `craft-libs` (`rev = e9331148...`) and `zed` (`rev = ed8dc1b6...`) Git pins and local `path` dependencies so `wildcards = "deny"` passes cleanly with zero lockfile changes (`Cargo.lock` `abca9566...`, `src-tauri/Cargo.lock` `95da492d...`). Both `deny.toml` and `spectracraft-mono/deny.toml` explicitly set `unmaintained = "all"` under `[advisories]` (`version = 2`), because `cargo-deny >= 0.20` otherwise defaults `[advisories] version = 2` to `unmaintained = "none"`; consequently, **full dependency validation (`check advisories bans licenses sources`) remains `FAIL` (`exit 1`)** on the upstream transitive `error[unmaintained]` advisories (`5` in root workspace, `4` in standalone `spectracraft-mono --all-features`, `1` in `src-tauri`) pending compatible upstream migrations. Verified directly via `cargo tree --locked -i <pkg>` across all three lockfiles (note: `docx-rs`, `ashpd 0.10.2`, and `rfd 0.17.2` are **not present** in any lockfile):

| Crate & Version | Advisory / Notice | Affected Lockfile Graphs | Exact `cargo tree --locked -i` Dependency Chains | Verified Upstream Migration Status (Checked 2026-12-02 / CI 2026-12-04) |
| --- | --- | --- | --- | --- |
| `chrono 0.4.45` | `RUSTSEC-2026-0543` (`error[unmaintained]`; affects all `chrono` versions) | Root `Cargo.lock`, `spectracraft-mono --all-features`, `src-tauri/Cargo.lock` | 1. `storytold/craft-libs` (`rev = e9331148...`): `craft-docx 0.1.0 -> spectracraft-mono`, `craft-drawingml 0.1.0 -> craft-docx 0.1.0`, and `craft-i18n 0.1.0 -> craft-host 0.1.0 -> craft-settings 0.1.0 -> spectracraft-mono` (`docx-rs` is not in any lockfile).<br>2. `zed-industries/zed` (`rev = ed8dc1b6...`, root `Cargo.lock` only): `gpui 0.2.2 -> {gpui_linux 0.1.0, gpui_platform 0.1.0, spectracraft-gpui 0.1.0}` and `scheduler 0.1.0 -> gpui 0.2.2`. | **Blocked upstream**: Both `storytold/craft-libs` `HEAD` (`092a2c6be3e16c3fd9f34e5c8e1ab475d87bf16a`) and `zed-industries/zed` `HEAD` (`a95b361b224c3066dedbe6a08a55de2807076af7`, `Cargo.toml:605` & `crates/gpui/Cargo.toml:86`) still depend directly on `chrono 0.4` rather than `jiff` or `time`. |
| `ttf-parser 0.25.1` | `RUSTSEC-2026-0192` (`error[unmaintained]`; superseded by `skrifa`) | Root `Cargo.lock` only (`spectracraft-mono` & `src-tauri` have `0` occurrences) | `zed-industries/zed` (`rev = ed8dc1b6...`): `ttf-parser 0.25.1 -> gpui 0.2.2 -> {gpui_linux 0.1.0 -> gpui_platform 0.1.0 -> spectracraft-gpui 0.1.0, gpui_platform 0.1.0 -> spectracraft-gpui 0.1.0, spectracraft-gpui 0.1.0}`. | **Blocked upstream**: `zed-industries/zed` `HEAD` (`a95b361b...`, `crates/gpui/Cargo.toml:95`) still declares `ttf-parser = "0.25"`. |
| `zvariant 5.15.1`<br>`zbus_names 4.3.5`<br>`zvariant_derive 5.15.1` | `RUSTSEC-2026-0370`<br>`RUSTSEC-2026-0371`<br>`RUSTSEC-2026-0372` (`error[unmaintained]`; merged into `zbus >= 6.0.0`) | Root `Cargo.lock` & `spectracraft-mono --all-features` (`src-tauri` has `0` occurrences) | 1. Optional `dialogs` feature in `spectracraft-mono`: `zbus 5.19.0 <- ashpd 0.11.1 <- rfd = "=0.15.4"` (`ashpd 0.10.2` is not in any lockfile).<br>2. Linux GPUI platform in `zed` (root `Cargo.lock` only): `zbus 5.19.0 <- ashpd 0.13.13 <- oo7 0.6.0 (zed-industries/oo7?rev=731c1215...) <- gpui_linux 0.1.0 <- gpui_platform 0.1.0` (alongside `zbus 6.5.0 <- notify-rust 4.19.0`). | **Candidate (`rfd 0.18.0`) evaluated separately; kept pinned at `rfd = "=0.15.4"`**: Isolated staging test of `rfd = "=0.18.0"` passed dependency resolution and `cargo check --locked -p spectracraft-mono --no-default-features --features dialogs` (`exit 0`), clearing `zbus 5` from standalone `spectracraft-mono` while root `Cargo.lock` still retains `zbus 5.19.0` via `zed` `gpui_linux -> oo7 0.6.0 -> ashpd 0.13.13`. Held out of main source until interactive native file-dialog runtime verification (`apps/spectracraft-gpui/src/app.rs`) runs on a host with a display (`DISPLAY`/`WAYLAND_DISPLAY`). |
| `pin-project-lite 0.2.19` (updated from `0.2.18`) | Resolved (`0` `warning[yanked]`) | Root `Cargo.lock` & `src-tauri/Cargo.lock` | `zbus 5.19.0`, `ashpd 0.11.1` / `0.13.13`, `gpui 0.2.2`, and `tauri 2.13.0` (`tokio 1.54.1`, `tao 0.38.0`, `glib 0.22.11`). | **Applied & Verified (2026-12-02)**: Updated `0.2.18 -> 0.2.19` (`f120c8d5...`) with zero transitive changes; verified `--locked` Clippy and unit suites across `spectracraft-gpui` (`18/18`), `src-tauri` (`10/10`), and `spectracraft-mono` `plugin-ffi` (`7/7`). Rollback: `cargo update [-p|--manifest-path src-tauri/Cargo.toml -p] pin-project-lite@0.2.19 --precise 0.2.18`. |
| `sha2 0.11.3` (updated from `0.11.2` in `src-tauri`) | Resolved (`0` `warning[yanked]`) | `src-tauri/Cargo.lock` (root `Cargo.lock` already at `0.11.3`) | `craft-offcrypto 0.1.0 -> craft-docx 0.1.0 -> spectracraft-mono` and `tauri-codegen 2.8.0 -> tauri-macros 2.8.0 -> tauri 2.13.0`. | **Applied & Verified (2026-12-02)**: Updated `0.11.2 -> 0.11.3` (`820083d4...`) in `src-tauri/Cargo.lock` with zero transitive changes; verified `--locked` `src-tauri` strict Clippy and `10/10` unit tests. Rollback: `cargo update --manifest-path src-tauri/Cargo.toml -p sha2@0.11.3 --precise 0.11.2`. |
