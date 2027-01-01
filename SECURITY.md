# Security Policy

## Scope

VectraCraft is a native Rust program that processes untrusted local audio files (WAV/FLAC/AIFF/M4A/MP3), preset/project JSON files, DAW interchange bundles, and optional C-ABI plugin host FFI calls (`--features plugin-ffi`).

Security-sensitive areas include:
- `crates/vx-*/src/` (zero-source-PCM synthesis primitives, dual-codec container framing, SHA-256 digests, bounded DSP allocations, `#![no_std]` OEM cartridges, embedded profile JSON validation)
- `vectracraft-mono/src/plugin_host.rs` & `include/vectracraft_plugin.h` (C-ABI FFI null-pointer/size validation and panic boundaries)
- `vectracraft-mono/src/{app_session,session_ledger,daw_bridge,report_export,settings_store,update_manager}.rs` (atomic writes, SHA-256 verification, path safety, bounded reads, update rollback)
- `apps/vectracraft-native/src/{app,bridge}.rs` (sole native `egui 0.36` desktop dialog path safety, epoch/guard fencing, off-thread I/O)

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, use **GitHub Private Vulnerability Reporting** (Security Advisories) on this repository to submit:
1. Affected component(s) and file paths.
2. Reproduction steps or minimal proof-of-concept input (e.g., malformed WAV/JSON or FFI call sequence).
3. Impact assessment and any suggested mitigation.

Maintainers will acknowledge reports and coordinate a fix before public disclosure.

## Standing Checklist

All file-handling, IPC, FFI, and export changes are audited against [`.agents/AGENTS.md`](./.agents/AGENTS.md) and [`.agents/skills/security-robustness-check/SKILL.md`](./.agents/skills/security-robustness-check/SKILL.md).
