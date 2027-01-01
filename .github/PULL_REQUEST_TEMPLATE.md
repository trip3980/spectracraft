## Summary

<!-- Describe what changed and why. Name any Rust crates/modules and adapters modified. -->

## Pipeline & Invariant Checklist

- [ ] Five-stage order preserved (`Stage 1 Dry -> Stage 2 Surgical Dry -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Plugin`).
- [ ] Zero original PCM blended into Stage 1–5 outputs; blind Before/After reporting stays isolated.
- [ ] Core/plugin/mobile dependency trees stay GPUI-free (`cargo tree --locked -p vectracraft-mono --no-default-features --features plugin-ffi` shows zero `gpui`/`eframe`/`egui`/`rodio`/`rfd`).
- [ ] `vectracraft-mono/SOURCE-SHA256.json` regenerated (`node scripts/verify-source-manifest.mjs --write && node scripts/verify-source-manifest.mjs`) if Rust sources or `Cargo.lock` changed.

## Verification Evidence

<!-- Mark each check PASS, FAIL, or NOT RUN (with concrete missing prerequisite). -->

| Check | Result | Notes |
| --- | --- | --- |
| `cargo test --locked` | | |
| `cargo test --locked -p vectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host` | | |
| `cargo tree --locked -p vectracraft-mono --no-default-features --features plugin-ffi` (isolation gate) | | |
| `cargo test --manifest-path apps/vectracraft-native/Cargo.toml -- --test-threads=1` | | |
| `cargo run --manifest-path craft-rig/Cargo.toml -- audit-footprint --enforce` | | |
| `node scripts/verify-source-manifest.mjs` | | |

## Skipped / Left Unchecked

<!-- One explicit line stating what was skipped or left unchecked. -->
