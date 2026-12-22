# SpectraCraft — Google AI Studio System Instructions (`AGENTS.md`)

1. TRUTH PRECEDENCE: Live Rust source files, `Cargo.toml` manifests, and fresh compiler or test stdout override every documentation or state file whenever any discrepancy exists. Never follow stale prose over live compiled code.

2. 100% PURE NATIVE RUST POLICY: Zero Python (.py or .ipynb) scripts, wrappers, or python3 CI commands anywhere in this repository; all physics proofs, corpus audits, CLI subcommands, and public examples must be written in compiled Rust under MITNC-1.0.

3. CLOUD RUN 4,096 MB ZERO-SWAP IN-MEMORY DISK BUDGET:
   - Every byte written anywhere on the container's writable overlay filesystem subtracts directly from the 4,096 MB RAM pool shared with `control-plane-api` (512 MiB) and Node/Bun.
   - Never run `--all-targets`, `--workspace`, incremental builds, DWARF debug builds, or multi-threaded linkers.
   - Enforce root `Cargo.toml` profiles across `[profile.dev]`, identically mirrored `[profile.dev.build-override]` (so shared proc-macro dependencies compile once rather than twice), and `[profile.test]`: `opt-level = 0`, `debug = 0`, `incremental = false`, `codegen-units = 1`, `lto = false`, with `opt-level = 1` on DSP math packages under `[profile.test.package.*]` to accelerate 44.1 kHz test loops while preserving cross-crate shared monomorphized generics.
   - Prefix every Cargo command with:
     `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RUSTFLAGS="-C debuginfo=0 -C link-arg=-Wl,--threads=1"`
   - Use `cargo check --locked --offline -p <crate> --lib` during inner edit loops (zero codegen, zero linking). Run `cargo test --locked --offline -p <crate> --lib` only after check passes, enforce `set -euo pipefail` with an explicit non-zero executed-test check (never mask failures behind `head` or `tail`), and immediately delete compiled test binaries (`rm -rf target/debug/deps/<crate>-* target/debug/incremental "$HOME/.bun/install/cache"`) as a non-root user so overlay RAM stays free.
   - Keep individual shell tool calls well under the 60-second applet timeout.

4. PERSISTENCE SPLIT (`/fs/write` VS. `/dev/exec`):
   - Shell commands (`run_command`) write only to ephemeral container memory and vanish after ~15 minutes idle or container restart.
   - Commit every durable source edit, `STATE.json` update, and `SOURCE-SHA256.json` update using native agent file tools (`write_to_file`, `replace_file_content`, or `delete_file`, backed by persistent `/fs/write`). Never store `.wav` corpora, PDFs, `.tar.gz`/ZIP archives, or `target/` directories inside persistent workspace folders.

5. ARCHITECTURE, FROZEN CORE & STRICT SINGLE-CRATE-PER-CHAT PACING:
   - Maintain at most 6 domain crates (`crates/sc-core`, `crates/sc-reperform`, `crates/sc-causal-vector`, `crates/sc-instruments`, `crates/sc-qa`, thin compatibility facade `spectracraft-mono`) plus isolated `apps/spectracraft-gpui` in `[workspace] exclude` (never fetch `zed`/`wgpu` git packs in the 4 GB container). Keep source modules between 200 and 500 lines; zero `.unwrap()` or `.expect()` in production or audio code; ArtCraft 3-pane dark UI (`#0b0c0e`/`#121417`/`#171a1f`, Geist Mono `tabular-nums`, zero modal alerts).
   - Treat `crates/sc-core` (Laws 1–24 in `docs/MATH_SPEC.md`) and `baseline-repeatability-v1.json` (8 `verified_protected` slots, 40/40 fixtures) as frozen read-only ground truth unless explicitly instructed to edit core math.
   - **Strict Single-Crate-Per-Chat Pacing Rule**: Execute at most ONE domain crate extraction per chat session — Slice 3 (`crates/sc-instruments`) in its own dedicated `+` chat and Slice 4 (`crates/sc-qa`) in a separate subsequent `+` chat. Never bundle full-repository source audits, multi-crate extractions, or doc sweeps into crate-extraction turns.
   - Keep exactly one JSON progress file (`STATE.json`) and one pure-equation reference (`docs/MATH_SPEC.md`) with zero philosophical prose. Touch at most 8–10 files per crate-extraction turn, refresh `SOURCE-SHA256.json` once at session end via `write_to_file`, and stop cleanly for a fresh `+` chat handoff.

6. CANONICAL REPOSITORY & MITNC-1.0 LICENSING:
   - Canonical repository URL is `https://github.com/trip3980/spectracraft` (never rewrite external third-party git dependency URLs such as `https://github.com/storytold/craft-libs` or `https://github.com/zed-industries/zed`).
   - All first-party SpectraCraft source code, mathematical specifications, prose, benchmarks, and configurations are governed exclusively by the **MIT + NO CLAUDE License (`MITNC-1.0`, `SPDX-License-Identifier: LicenseRef-MITNC-1.0`)** in root `LICENSE` (`license-file = "LICENSE"` / `publish = false` in Cargo manifests).

7. UNIFIED `sc_instruments::book_priors` AUTHORITY (THREE-WAY SEPARATION):
   - `crates/sc-instruments/src/book_priors/` (`CATALOG_204` + `solvers.rs` + `bridge_legacy_studio_source`) is the **single authoritative physical-instrument and vocal book-knowledge engine** across all 204 selectable instruments, maker models, piano scales, pickup wirings, woodwinds, brass, organs, tuned percussion, and human vocal archetypes.
   - Future `sc-reperform` analysis, pitch/inharmonicity solvers, non-integer partial trackers, Law-23 Constructive Vector Re-Bodying target projections, and GPUI instrument pickers MUST consume `sc_instruments::book_priors` (using `bridge_legacy_studio_source` to upgrade legacy hints).
   - `crates/sc-instruments/src/studio_catalog.rs` remains scoped strictly to virtual capture rooms, 972 microphones, 32 surface absorption materials, and 6-band 3D image-source reflections; legacy `source-profiles-138.json` entries stay for backward compatibility only and never override `book_priors`.
   - `crates/sc-instruments/src/reference_profiles.rs` remains scoped strictly to legacy gentle UI tone-character slider hints and never competes with `book_priors`.
   - Direct both Way-IN de-coloration/partial-protection (`analyze_way_in_decoloration`) and Way-OUT virtual mic/room rendering (`render_way_out_three_stage_studio`) through `sc_instruments::book_priors::studio_pipeline`, preserving bit-identical dry pass-through whenever `enable_virtual_room_and_mic_out` is `false`.
