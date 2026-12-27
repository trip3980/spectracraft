# Contributing to VectraCraft VX (Vector Exchange)

> **Open Inspection, Closed Contribution — Undivided Sole Copyright Policy**

`VectraCraft` and `VectraCraft VX (Vector Exchange)` follow the SQLite **"open inspection, closed contribution"** engineering model:

1. **Open Inspection & Reproducible Bug Reports Welcome**: The full 100% pure-Rust codebase is published publicly at `https://github.com/trip3980/vectracraft-vx` so musicians, students, researchers, ArtCraft community builders, and prospective commercial `VectraCraft VX` licensees can audit every mathematical proof, physical law, and deterministic test gate. Reproducible bug reports and `>= 12`-character `breaking_input` failure cases via GitHub Issues are warmly welcomed.
2. **Closed External Pull Requests (Undivided Authorship)**: External pull requests and third-party code patches are **not** merged into this repository. Any valid defect reported in an issue is re-implemented clean-room by the sole author and copyright holder (**Robert Malcolm Sawin III**, `trip3980@gmail.com`) so 100% of first-party copyright remains undivided, clean-room verified, and dual-licensable without contributor-agreement entanglement. Independent forks created for personal experimentation under Section 1 of [`LICENSE`](./LICENSE) are conducted on each experimenter's own time and remain bound by [`LICENSE`](./LICENSE).
3. **Permissive Community Tooling (`CraftRig`)**: The vendor-agnostic pure-Rust engineering steward incubated under `craft-rig/` is separately dual-licensed under permissive `MIT OR Apache-2.0` as an open gift back to the ArtCraft and Rust engineering communities.

## Non-Negotiable Architecture Rules

1. **Preserve the Five-Stage Pipeline Order**:
   `Stage 1: Dry Regeneration -> Stage 2: Surgical Region Editing (dry only) -> Stage 3: Optional Microphone -> Stage 4: Optional Space/Room -> Stage 5: Optional Plugin Slot`
2. **Native Rust Only (`VC-PLATFORM-01`)**:
   - All DSP, Stage 1 persistent-state physics, four-band wave-image splicing, Rosetta 204 healing, non-destructive shadow-folder batch mirroring, and DAW plugin hosting live in `vectracraft-mono/` and `crates/vc-*`.
   - Native shells stay thin Rust control/viewer surfaces over `vectracraft-mono`: `apps/vectracraft-gpui/` is the sole native desktop (Windows/Linux/macOS) matching `storytold/artcraft` three-pane craft discipline, and `src-tauri/` is mobile-only packaging (Android/iOS, excluded from root workspace).
3. **Dependency Tree Isolation (`VC-WORKSPACE-01`)**:
   - `crates/vc-codec`, `crates/vc-core`, `crates/vc-reperform`, `crates/vc-instruments`, `crates/vc-qa`, and `vectracraft-mono` form the headless root workspace; `apps/vectracraft-gpui/`, `src-tauri/`, `research/vectracraft-causal-lab/`, and `craft-rig/` live in `[workspace] exclude`.
   - Core, DAW plugin-host (`vectracraft-mono --no-default-features --features plugin-ffi`), CLI, and mobile (`src-tauri/`) dependency trees MUST remain 100% free of `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, and `rfd`.

## Verification Suite

```bash
cargo test --locked
cargo check --locked -p vectracraft-mono --lib --no-default-features --features plugin-ffi
cargo clippy --locked --lib --bins --tests -- -D warnings
cargo fmt --all --check
cargo test --manifest-path apps/vectracraft-gpui/Cargo.toml -- --test-threads=1
cargo test --manifest-path research/vectracraft-causal-lab/Cargo.toml
cargo test --manifest-path craft-rig/Cargo.toml
node scripts/verify-source-manifest.mjs
node scripts/verify-research-docs.mjs
node scripts/verify-gpui-and-mirror-hygiene.mjs
node scripts/verify-ui-wiring.mjs
```
