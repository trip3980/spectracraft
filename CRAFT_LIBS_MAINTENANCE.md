# `craft-libs` & ArtCraft Maintenance Guide

SpectraCraft uses crates from [`storytold/craft-libs`](https://github.com/storytold/craft-libs) through explicit, non-floating Git pins and a single thin compatibility module so upstream updates are deliberate, diffable, and low-risk.

---

## 1. Current Pinned Dependencies

Declared in root `Cargo.toml` under `[workspace.dependencies]` (and mirrored in `apps/spectracraft-gpui/Cargo.toml` and `src-tauri/Cargo.toml`; allowed in both `spectracraft-mono/deny.toml` and root `deny.toml` under `[sources].allow-git`):

```toml
craft-atomic    = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-audio-dsp = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-docpath   = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-docx      = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-ease      = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5", features = ["serde"] }
craft-geom      = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-midi      = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5", default-features = false }
craft-naming    = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-pathops   = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-pdf       = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5", default-features = false }
craft-settings  = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-wordmodel = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5" }
craft-zip       = { version = "=0.1.0", git = "https://github.com/storytold/craft-libs", rev = "96cf105d3ab38cb435426856d7dc7daa442517b5", default-features = false }
```

- **Never track a floating branch** (`branch = "main"` is forbidden).
- **Strict GPUI Framework Guardrail**: Never link `craft-theme`, `craft-theme-*`, `craft-behavior`, `craft-layers`, `craft-menu`, `craft-ui`, `craft-ui-*`, `craft-window`, `storytold/artcraft`, or any `features = ["ui"]` / `["egui"]` from `craft-libs` (`craft-theme` pulls `ecolor = "0.37"` unconditionally; upstream `craft-ui` targets `egui`/`eframe`). SpectraCraft's sole native desktop (`apps/spectracraft-gpui`) stays 100% on Zed's **GPUI**, with design tokens ported directly into `apps/spectracraft-gpui/src/theme.rs`.
- **Never import `craft-math` for audio DSP or curves**: `craft-math` is strictly the OOXML/OMML/LaTeX equation tree used transitively by `craft-wordmodel` and `craft-docx`.
- `storytold/craft-libs` does not currently publish semver Git tags; therefore pins use an explicit commit `rev`. Once release tags exist (e.g. `v0.1.0`), replace `rev = "..."` with `tag = "v0.1.0"`.
- Builds never auto-update `craft-libs` and never fail merely because a newer tag or commit exists upstream.

---

## 2. Thin Compatibility Isolation Surfaces (`report_export.rs` & `settings_store.rs`)

All direct calls into `craft-libs` crates are isolated inside thin domain-boundary modules:
- **`spectracraft-mono/src/report_export.rs`** — isolates `craft_pdf`, `craft_atomic`, `craft_wordmodel` + `craft_docx` (feature `docx`), `craft_midi`, plus thin wrappers for `craft_naming` and `craft_docpath`.
- **`spectracraft-mono/src/settings_store.rs`** — isolates `craft_settings` and `craft_naming::replace_reserved` for preset names.
- **`spectracraft-mono/src/metrics.rs` & `room_bench.rs`** (feature `loudness`) — isolates `craft_audio_dsp::loudness::LoudnessMeter` (replacing external `ebur128 = "=0.1.10"`).
- **`spectracraft-mono/src/platform.rs`** — isolates `craft_docpath` for safe local/URL asset path validation.
- **`spectracraft-mono/src/bench.rs`** (feature `bench`) — isolates `craft_zip::{has_traversal_component, sanitize_path}` alongside unified `zip = "=9.8.2"`.
- **`crates/sc-reperform/src/vector_bezier.rs`** — isolates `craft_geom`, `craft_pathops`, and `craft_ease` for Base-Spine + Micro-Residual note curves.

### Exact Upstream Symbols Currently Consumed

| Crate | Wrapper Module | Symbols Consumed |
| --- | --- | --- |
| `craft-pdf` (`default-features = false`) | `report_export.rs` | `craft_pdf::classic::Writer::{with_capacity, object, stream, finish}`, `craft_pdf::classic::Error` |
| `craft-atomic` | `report_export.rs` | `craft_atomic::{atomic_write, write_new, written_but_not_flushed}` |
| `craft-audio-dsp` (feature `loudness`) | `metrics.rs`, `room_bench.rs` | `craft_audio_dsp::loudness::LoudnessMeter::{new, process_interleaved, end_program, integrated, max_short_term, loudness_range, true_peak_dbtp}` |
| `craft-docpath` | `report_export.rs`, `platform.rs` | `craft_docpath::{classify, is_local, resolve_absolute, read_file_url, PathKind}` |
| `craft-ease` (feature `serde`) | `crates/sc-reperform/src/vector_bezier.rs` | `craft_ease::{CustomEase, EasePoint, Vec2, MAX_EASE_POINTS, MAX_EASE_Y}` |
| `craft-geom` | `crates/sc-reperform/src/vector_bezier.rs` | `craft_geom::{Anchor, AnchorKind, CubicBez, Point, Vec2}` |
| `craft-naming` | `report_export.rs`, `settings_store.rs` | `craft_naming::{replace_reserved, split_ext}` |
| `craft-pathops` | `crates/sc-reperform/src/vector_bezier.rs` | `craft_pathops::fit_cubics_through` |
| `craft-wordmodel` (default feature `docx`) | `report_export.rs` | `craft_wordmodel::{Document, CoreProps, Block, Paragraph, ParaProps, CharProps, Rgb, TextColor, Table, Row, Cell, para_block}` |
| `craft-docx` (default feature `docx`) | `report_export.rs` | `craft_docx::{set_application_name, write, read, DocxError}` |
| `craft-midi` (`default-features = false`) | `report_export.rs` | `craft_midi::{PPQ, Smf, SmfTrack, Sequence, Note, write_smf, read_smf}` |
| `craft-settings` | `settings_store.rs` | `craft_settings::{Settings, Location, SettingsStore, DocumentMut, MigrateError}` |
| `craft-zip` (`default-features = false`, feature `bench`) | `bench.rs` | `craft_zip::{has_traversal_component, sanitize_path}` |

If a future `craft-libs` release changes any of these signatures, only the corresponding wrapper module needs to be adapted; Stage 1 dry physics (`string_state.rs`, `reperform.rs`), pipeline (`pipeline.rs`), native GPUI desktop (`apps/spectracraft-gpui`), and CLI (`spectracraft-qa.rs`) remain untouched.

---

## 3. Manual Update-Check & Pin-Bump Procedure

### Step 1 — Check Current Pins & Compare Against Upstream (Launch or CLI)

On startup (opt-in via `settings.updates.check_on_launch` in local `config.toml`), SpectraCraft runs a non-blocking background update check for pinned `craft-libs` crates and direct `Cargo.toml` dependencies. Mutating update actions acquire an exclusive `.spectracraft-update.lock` and execute all Cargo resolution, fetches, and verification gates inside an isolated temporary staging workspace with explicit subprocess timeouts before atomically publishing manifests to the live workspace:
1. **`Update now`** — stages explicit pin bumps in an isolated temporary workspace, runs `cargo update`, and requires both the mandatory 10-second 20 Hz–20 kHz sweep test and Rust library unit suite to pass before atomically publishing `Cargo.toml` / `Cargo.lock` (if live publish fails partway, restores pre-update snapshots and verifies SHA-256 bytes before reporting `rolled_back: true`).
2. **`Download and update later`** — resolves and fetches the selected target's lockfile and crate sources inside isolated staging (without mutating live manifests) and persists a structured `StagedTarget { pin, kind, display_label }` for subsequent confirmation.
3. **`Not now`** — does nothing and remembers dismissal for the session/version until next launch or a newer release.

---

### Optional `bench` Feature Advisory Review (`RUSTSEC-2026-0429` Historical / `zip = 9.8.2` + `craft-zip`)

- `zip = "=9.8.2"` (`default-features = false, features = ["deflate-flate2"]`, aligned with `craft-zip` on `flate2/rust_backend` to eliminate the duplicate `zip 9.9.0` / `zlib-rs` split) is strictly an optional dependency behind `--features bench` (never compiled into default CLI, QA, native desktop, or Tauri 2 builds).
- Historical `RUSTSEC-2026-0429` affected `ZipArchive::extract`, which SpectraCraft **never calls** (`spectracraft-mono/src/bench.rs` only streams individual allowlisted WAV entries in memory).
- Defense-in-depth bounds enforced in `spectracraft-mono/src/bench.rs`: `MAX_ARCHIVE_ENTRIES = 4096`, per-entry `Read::take(64 MiB)`, shared cumulative archive budget `256 MiB`, null-byte rejection, and `craft_zip::{has_traversal_component, sanitize_path}`.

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

1. Diff upstream changes for the exact consumed symbols listed in Section 2 (`crates/{atomic,audio-dsp,docpath,docx,ease,geom,midi,naming,pathops,pdf,settings,wordmodel,zip}`).
2. Update the explicit `tag = "vX.Y.Z"` (or `rev = "<commit>"`) for all 13 headless `craft-*` crates across all **three** manifests: root `Cargo.toml`, `apps/spectracraft-gpui/Cargo.toml`, and `src-tauri/Cargo.toml`, and update `CRAFT_LIBS_PIN_KIND` / `CRAFT_LIBS_PIN` in `spectracraft-mono/src/report_export.rs`.
3. Refresh the root and `src-tauri` lockfiles deliberately (never run `cargo` on `apps/spectracraft-gpui` inside the 4 GB container; CI checks the standalone desktop manifest separately):
   ```sh
   cargo update -p craft-atomic -p craft-audio-dsp -p craft-docpath -p craft-docx -p craft-ease -p craft-geom -p craft-midi -p craft-naming -p craft-pathops -p craft-pdf -p craft-settings -p craft-wordmodel -p craft-zip
   cargo update --manifest-path src-tauri/Cargo.toml -p craft-atomic -p craft-audio-dsp -p craft-docpath -p craft-docx -p craft-ease -p craft-geom -p craft-midi -p craft-naming -p craft-pathops -p craft-pdf -p craft-settings -p craft-wordmodel -p craft-zip
   ```
4. If an upstream API changed, update only the corresponding wrapper module (`report_export.rs`, `settings_store.rs`, `metrics.rs`, `room_bench.rs`, `platform.rs`, `bench.rs`, or `crates/sc-reperform/src/vector_bezier.rs`). Do not touch Stage 1 dry physics (`string_state.rs`, `reperform.rs`, `cue_passes.rs`).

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

# 4. Standalone native GPUI desktop check & tests (runs on desktop hosts / GitHub CI)
cargo check --manifest-path apps/spectracraft-gpui/Cargo.toml --locked
cargo test --manifest-path apps/spectracraft-gpui/Cargo.toml --locked
```

Finally, verify in the native GPUI desktop workstation (`apps/spectracraft-gpui`) that waveform/spectrogram tiles, PDF export (`craft-pdf`), DOCX export (`craft-docx`), and Markdown fallback remain readable.

---

## 4. Shared ArtCraft Integration Points

If SpectraCraft later shares document models, timelines, preferences, or desktop widgets with other ArtCraft applications (**PhotoCraft**, **FilmCraft**, **DeckCraft**, etc.), adopt the shared crates in `storytold/craft-libs` instead of duplicating types:

| Shared Crate | Domain | Current Status | Integration Guidance |
| --- | --- | --- | --- |
| `craft-pdf` | Dark-mode PDF white papers & embedded plots | **Active** (`report_export.rs`) | Keep all calls behind `report_export.rs`. |
| `craft-atomic` | Crash-safe atomic file writes (with `written_but_not_flushed`) | **Active** (`report_export.rs`) | Route all WAV/JSON/PDF/DOCX/MIDI/MD writes through `report_export::atomic_write_bytes`. |
| `craft-audio-dsp` | Pure-Rust BS.1770-4 / EBU R128 loudness metering | **Active** (`metrics.rs`, `room_bench.rs`, feature `loudness`) | Replaces external `ebur128 = "=0.1.10"`; never alters Stage 1 dry physics invariants. |
| `craft-docpath` | Safe local/URL path classification & resolution | **Active** (`report_export.rs`, `platform.rs`) | Blocks UNC/SMB/ADS/non-file schemes on project & DAW paths. |
| `craft-wordmodel` | Shared structured document model | **Active** (`report_export.rs`, feature `docx`) | Builds structured headings, metadata, and tables for native OOXML `.docx` reports. |
| `craft-docx` | Word (`.docx`) export | **Active** (`report_export.rs`, feature `docx`) | Exports OOXML `.docx` white papers natively; minimal `--no-default-features` C-ABI builds keep Markdown fallback. |
| `craft-ease` | Normalized easing curves (`CustomEase`, `EasePoint`) | **Active** (`crates/sc-reperform/src/vector_bezier.rs`) | Encodes time-monotonic curve envelopes with `serde` support. |
| `craft-geom` | 2D anchors, cubic Beziers, and geometry types | **Active** (`crates/sc-reperform/src/vector_bezier.rs`) | Stores Base-Spine + Micro-Residual note curves (`Anchor`, `CubicBez`, `Point`). |
| `craft-midi` | Standard MIDI File (960-PPQ SMF) cues | **Active** (`report_export.rs`) | Emits sample-accurate SMF Format-1 `cues-markers.mid` files in DAW interchange bundles. |
| `craft-naming` | Cross-platform filename/preset sanitization | **Active** (`report_export.rs`, `settings_store.rs`) | Replaces reserved OS characters via `craft_naming::replace_reserved`. |
| `craft-pathops` | Cubic Bezier fitting (`fit_cubics_through`) | **Active** (`crates/sc-reperform/src/vector_bezier.rs`) | Fits clean macro pitch spines without over-smoothing micro-vibrato. |
| `craft-zip` | Safe archive path checks (aligned on `zip 9.8.2`) | **Active** (`bench.rs`, feature `bench`) | Replaces hand-rolled `..` checks and shares one `zip 9.8.2` + `flate2/rust_backend`. |
| `craft-timeline` | Shared timeline tracks, clips, markers | Stable future integration point | Adopt headless models only (never `features = ["ui"]`) if SpectraCraft expands into multi-clip timelines. |
| `craft-ui` / `craft-theme` | Shared ArtCraft desktop widgets & theme | **Excluded** (native desktop uses GPUI) | Strictly keep desktop UI on Zed **GPUI** (`apps/spectracraft-gpui`); never link `craft-theme*`, `craft-ui*`, `craft-window`, `storytold/artcraft`, or `egui`/`eframe`. Brutalist tokens ported directly into `apps/spectracraft-gpui/src/theme.rs`. |
| `craft-settings` | Cross-app settings, preferences & `PresetFolder` | **Active** (`settings_store.rs`) | Stores local uncommitted `config.toml` (`SettingsStore` schema v2 with `WorkspacePrefs` & `ReconstructDefaults`) and named Stage 1 JSON presets via `craft_settings::presets::PresetFolder` (`<settings_dir>/presets/reconstruct/`). |
| `craft-math` | OOXML/OMML/LaTeX equation tree | **Do not import for DSP** | Used transitively by `craft-wordmodel` / `craft-docx` only. |
| `storytold/craft-anything` (`43e0021289ee69ab641e5c24d32f6e13f21a1102`) | Binary/format reverse-engineering & `egui` desktop | Inspected (`SC-CRAFT-01`) — **Excluded** | Targets general binary disassembly/format inspection + `egui-wgpu` UI; zero crates imported. |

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
