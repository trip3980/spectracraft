---
name: security-robustness-check
description: Standing security, file-handling, and pre-export robustness checklist for SpectraCraft. Run whenever the user requests a security, robustness, or pre-export audit, or whenever new file-handling, upload, IPC, or DAW export code is added.
---

# SpectraCraft Security & Robustness Check

Authoritative mirror of `/SPECTRACRAFT_BIBLE.md` Section 09. Follow this checklist on every security/robustness/pre-export audit and whenever file-handling, upload, IPC, or export code changes.

## Standing Constraints

- **Native Rust Only**: All engine (`spectracraft-mono/`), desktop (`apps/spectracraft-gpui/`), mobile IPC (`src-tauri/src/lib.rs`), and interchange (`spectracraft-mono/src/daw_bridge.rs`) logic lives strictly in Rust. Zero browser or TypeScript surfaces are permitted.
- **Do not alter protected audio invariants**: never change Stage 1 persistent-state physics (`string_state.rs`), additive re-pick, continuous bend, zero original PCM leakage, or blind Before/After reporting (`technical_report.rs`).
- **Make only safe, obvious fixes** unless broader changes are explicitly requested.
- **Record unavailable host checks honestly** as `NOT RUN` with the concrete missing prerequisite.

## Checklist

### Critical
1. **No secrets, signing keys, or API keys** in source files or committed manifests.
2. **Native Rust boundary**: All DSP, session state, validation, and file I/O execute in native Rust (`spectracraft-mono/`, `apps/spectracraft-gpui/`, `src-tauri/`).
3. **WAV & manifest validation**: validate type (RIFF/WAVE + `fmt ` PCM/IEEE-float, 8–96 kHz, valid `data` chunk), schema (`project.json`, `session-manifest.json`, `cues.json`), and SHA-256 digests before mutating session state.
4. **Zero original PCM / bedroom noise leakage**: verify Stage 1 (`reperform.rs`, `voice_model.rs`, `string_state.rs`) and DAW export stems (`daw_bridge.rs`) never open or blend original PCM (`original_audio_opened: false`).
5. **Private, cleaned temp files and session folders**: create mobile sandbox/session dirs owner-only (`0700`), temp files owner-only (`0400`/`0600`), clean up rejected/evicted/stale folders, never leave temp dirs world-readable.

### High Priority
6. **Input & FFI validation** on all inputs reaching CLI commands, GPUI actions, C-ABI FFI (`plugin_host.rs`), or Tauri mobile IPC (`src-tauri/src/lib.rs`).
7. **Path traversal & overwrite protection** on any file paths accepted from UI dialogs, CLI, project manifests, or IPC (reject `..`, NUL/control chars, enforce directory confinement, refuse overwriting original source WAV).
8. **Error & panic hygiene**: errors across GPUI, CLI, and Tauri IPC must remain actionable without leaking sensitive host secrets or unwinding panics across C-ABI FFI.
9. **Tauri mobile CSP & ACL posture**: keep `src-tauri/tauri.conf.json` CSP and `src-tauri/capabilities/default.json` least-privilege.
10. **Dependency health & pinning**: check `Cargo.toml`, `spectracraft-mono/Cargo.toml`, `src-tauri/Cargo.toml`, and `Cargo.lock` via `cargo deny check advisories` for known vulnerabilities and unpinned ranges.
11. **DAW interchange sanitization**: `daw_bridge.rs` must never write original audio or unsanitized user data (control chars, XML metacharacters, CSV/TSV formula prefixes) into exported `.sesx`, `.csv`, `.tsv`, or `.scraft.json` files.

### Medium Priority
12. **Uncommitted local config**: `.env`, `.env.local`, and `config.toml` are gitignored and not committed.
13. **Minimal logging**: Rust logs do not record full audio paths or user data unnecessarily.
14. **Bounded caches & session maps**: `SpectrogramTileCache`, `RevisionLedger`, and `JobRunner` enforce upper bounds with eviction and disk cleanup.
15. **Tauri & desktop path checks**: `src-tauri/src/lib.rs`, `apps/spectracraft-gpui/src/app.rs`, and `spectracraft-mono/src/app_session.rs` validate file paths (extension, no `..`, no control chars, regular file / safe output directory) before reading or writing.

## Output Format
Report findings grouped by **Critical**, **High**, and **Medium**, list exact Rust files modified, note verified checks, and end with any `NOT RUN` host-blocked commands.
