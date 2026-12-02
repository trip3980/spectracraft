# Contributing to SpectraCraft

> **SpectraCraft is a native Rust program only; no web or TypeScript surface is supported.**

Thank you for helping improve **SpectraCraft**. Please read the authoritative project specification ([`SPECTRACRAFT_SPEC.md`](./SPECTRACRAFT_SPEC.md)) and operational guide ([`SPECTRACRAFT_BIBLE.md`](./SPECTRACRAFT_BIBLE.md)) before opening a pull request.

## Non-Negotiable Architecture Rules

1. **Preserve the Five-Stage Pipeline Order**:
   `Stage 1: Dry Regeneration -> Stage 2: Surgical Region Editing (dry only) -> Stage 3: Optional Microphone -> Stage 4: Optional Space/Room -> Stage 5: Optional Plugin Slot`
2. **Native Rust Only (`SC-PLATFORM-01`)**:
   - All DSP, Stage 1 persistent-state physics, additive re-pick, continuous pitch bends, blind Before/After reporting, session/revision ledgers, and DAW plugin hosting live strictly in `spectracraft-mono/`.
   - Native shells stay thin Rust control/viewer surfaces over `spectracraft-mono`: `apps/spectracraft-gpui/` is the sole native desktop (Windows/Linux/macOS) and `src-tauri/` is mobile-only packaging (Android/iOS, excluded from root workspace). Never add or re-introduce browser, React, Express, or TypeScript surfaces.
3. **Dependency Tree Isolation (`SC-WORKSPACE-01`)**:
   - `apps/spectracraft-gpui/` is an opt-in workspace member sharing the single root `Cargo.lock` while `default-members = ["spectracraft-mono"]` ensures plain `cargo` commands never pull GPUI.
   - Core, DAW plugin-host (`spectracraft-mono --no-default-features --features plugin-ffi`), CLI, and mobile (`src-tauri/`) dependency trees MUST remain 100% free of `gpui`, `gpui_platform`, `eframe`, `egui`, `rodio`, and `rfd` (enforced by the CI `cargo tree` isolation gate).
4. **Zero Original PCM Leakage & Blind Reporting**:
   - Never blend original input PCM into Stage 1–5 outputs or pass reference audio into the blind Before/After analyzers.
   - Never weaken verification assertions or thresholds just to obtain green CI.

## Verification Checklist Before Opening a PR

Run the checks relevant to the areas you changed:

```bash
# Core Rust engine, DAW plugin host, CLI & integration suites (Rust 1.95+)
cargo test --locked
cargo check --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi
cargo test --locked -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host
cargo tree --locked -p spectracraft-mono --no-default-features --features plugin-ffi
cargo clippy --locked --lib --bins --tests -- -D warnings
cargo fmt --all --check

# Sole Native GPUI Desktop Workstation (Windows/Linux/macOS; opt-in member, Rust 1.100.0 per apps/spectracraft-gpui/rust-toolchain.toml)
cargo check --locked -p spectracraft-gpui
cargo test --locked -p spectracraft-gpui
cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings
cargo fmt -p spectracraft-gpui -- --check

# Tauri 2 Mobile-Only Rust Shell (Android/iOS; excluded from root workspace)
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml

# Source Integrity Manifest (required after any Rust source change under spectracraft-mono/)
node scripts/verify-source-manifest.mjs --write
node scripts/verify-source-manifest.mjs
```

## Evidence & Honest Reporting

- Record any verification you could not run locally (e.g., macOS/Windows native builds, live GPU/audio hardware, or external DAW host loading) explicitly as `NOT RUN` with the missing prerequisite.
- Update [`AUDIT_PROGRESS.md`](./AUDIT_PROGRESS.md) when addressing tracked findings or platform verification gates.

## License

By contributing to SpectraCraft, you agree that your contributions will be licensed under the Apache License, Version 2.0 (see [`LICENSE`](./LICENSE)).
