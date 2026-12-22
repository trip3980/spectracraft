# SpectraCraft — Google AI Studio System Instructions (`AGENTS.md`)

1. TRUTH PRECEDENCE: Live Rust source files, `Cargo.toml` manifests, and fresh compiler or test stdout override every documentation or state file whenever any discrepancy exists. Never follow stale prose over live compiled code.

2. CLOUD RUN 4,096 MB ZERO-SWAP IN-MEMORY DISK BUDGET:
   - Every byte written anywhere on the container's writable overlay filesystem subtracts directly from the 4,096 MB RAM pool shared with `control-plane-api` (512 MiB) and Node/Bun.
   - Never run `--all-targets`, `--workspace`, incremental builds, DWARF debug builds, or multi-threaded linkers.
   - Enforce root `Cargo.toml` profiles across `[profile.dev]`, identically mirrored `[profile.dev.build-override]` (so shared proc-macro dependencies compile once rather than twice), and `[profile.test]`: `opt-level = 0`, `debug = 0`, `incremental = false`, `codegen-units = 1`, `lto = false`, with `opt-level = 1` on DSP math packages under `[profile.test.package.*]` to accelerate 44.1 kHz test loops while preserving cross-crate shared monomorphized generics.
   - Prefix every Cargo command with:
     `CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RUSTFLAGS="-C debuginfo=0 -C link-arg=-Wl,--threads=1"`
   - Use `cargo check --locked --offline -p <crate> --lib` during inner edit loops (zero codegen, zero linking). Run `cargo test --locked --offline -p <crate> --lib` only after check passes, enforce `set -euo pipefail` with an explicit non-zero executed-test check (never mask failures behind `head` or `tail`), and immediately delete compiled test binaries (`rm -rf target/debug/deps/<crate>-* target/debug/incremental /root/.bun/install/cache`) so overlay RAM stays free.
   - Keep individual shell tool calls well under the 60-second applet timeout.

3. PERSISTENCE SPLIT (`/fs/write` VS. `/dev/exec`):
   - Shell commands (`run_command`) write only to ephemeral container memory and vanish after ~15 minutes idle or container restart.
   - Commit every durable source edit, `STATE.json` update, and `SOURCE-SHA256.json` update using native agent file tools (`write_to_file` or `replace_file_content`, backed by persistent `/fs/write`). Never store `.wav` corpora, PDFs, ZIPs, or `target/` directories inside persistent workspace folders.

4. ARCHITECTURE, FROZEN CORE & SINGLE-SLICE SESSIONS:
   - Maintain at most 6 domain crates (`crates/sc-core`, `crates/sc-reperform`, `crates/sc-causal-vector`, `crates/sc-instruments`, `crates/sc-qa`, thin compatibility facade `spectracraft-mono`) plus isolated `apps/spectracraft-gpui` excluded from root `default-members`. Keep source modules between 200 and 500 lines; zero `.unwrap()` or `.expect()` in production or audio code; ArtCraft 3-pane dark UI (`#0b0c0e`/`#121417`/`#171a1f`, Geist Mono `tabular-nums`, zero modal alerts).
   - Treat `crates/sc-core` (Laws 1–24 in `docs/MATH_SPEC.md`) and `baseline-repeatability-v1.json` (8 `verified_protected` slots, 40/40 fixtures) as frozen read-only ground truth unless explicitly instructed to edit core math.
   - Keep exactly one JSON progress file (`STATE.json`) and one pure-equation reference (`docs/MATH_SPEC.md`) with zero philosophical prose. Touch at most 8–10 files per turn, refresh `SOURCE-SHA256.json` once at session end via `write_to_file`, and stop cleanly for a fresh `+` chat handoff.
