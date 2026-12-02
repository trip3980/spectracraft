# `craft-libs` & ArtCraft Maintenance Guide

SpectraCraft uses crates from [`storytold/craft-libs`](https://github.com/storytold/craft-libs) through explicit, non-floating Git pins and a single thin compatibility module so upstream updates are deliberate, diffable, and low-risk.

---

## 1. Current Pinned Dependencies

Declared in root `Cargo.toml` under `[workspace.dependencies]` (inherited by `spectracraft-mono/Cargo.toml`, and allowed in both `spectracraft-mono/deny.toml` and root `deny.toml` under `[sources].allow-git`):

```toml
craft-atomic    = { git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
craft-docx      = { git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
craft-midi      = { git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913", default-features = false }
craft-pdf       = { git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913", default-features = false }
craft-settings  = { git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
craft-wordmodel = { git = "https://github.com/storytold/craft-libs", rev = "e9331148a476be40bbef463848ad81d11f7d8913" }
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

### Optional `bench` Feature Advisory Review (`RUSTSEC-2026-0429` / `zip = 2.4.2`)

- `zip = "=2.4.2"` is strictly an optional dependency behind `--features bench` (never compiled into default CLI, QA, native desktop, or Tauri 2 builds).
- `RUSTSEC-2026-0429` affects `ZipArchive::extract`, which SpectraCraft **never calls** (`spectracraft-mono/src/bench.rs` only streams individual allowlisted WAV entries in memory).
- Defense-in-depth bounds enforced in `spectracraft-mono/src/bench.rs`: `MAX_ARCHIVE_ENTRIES = 4096`, per-entry `Read::take(64 MiB)`, total archive budget `256 MiB`, and strict rejection of absolute/parent-traversal paths.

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
| `craft-settings` | Cross-app settings & preference storage | **Active** (`settings_store.rs`) | Stores local uncommitted `config.toml` with versioned schema & unknown-key preservation. |
| `craft-audio` / `craft-audio-dsp` | Shared audio container / utility DSP | Evaluate selectively | Never replace or alter SpectraCraft Stage 1 dry physics invariants. |
