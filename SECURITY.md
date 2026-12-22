# Security Policy

## Scope

SpectraCraft is a native Rust program that processes untrusted local audio files (WAV), preset/project JSON files, DAW interchange bundles, optional C-ABI plugin host FFI calls (`--features plugin-ffi`), and mobile Tauri IPC commands.

Security-sensitive areas include:
- `crates/sc-{core,reperform,instruments}/src/` (zero-source-PCM synthesis primitives, SHA-256 digests, bounded DSP allocations, embedded profile JSON validation)
- `spectracraft-mono/src/plugin_host.rs` & `include/spectracraft_plugin.h` (C-ABI FFI null-pointer/size validation and panic boundaries)
- `spectracraft-mono/src/{app_session,session_ledger,daw_bridge,report_export,settings_store,update_manager}.rs` (atomic writes, SHA-256 verification, path safety, bounded reads, update rollback)
- `apps/spectracraft-gpui/src/{app,bridge}.rs` (native desktop dialog path safety, epoch/guard fencing, off-thread I/O)
- `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json` (mobile sandbox confinement, CSP, ACL capabilities, `ScopedHandleRegistry`)

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, use **GitHub Private Vulnerability Reporting** (Security Advisories) on this repository to submit:
1. Affected component(s) and file paths.
2. Reproduction steps or minimal proof-of-concept input (e.g., malformed WAV/JSON or FFI call sequence).
3. Impact assessment and any suggested mitigation.

Maintainers will acknowledge reports and coordinate a fix before public disclosure.

## Standing Checklist

All file-handling, IPC, FFI, and export changes are audited against [`.agents/AGENTS.md`](./.agents/AGENTS.md) and [`.agents/skills/security-robustness-check/SKILL.md`](./.agents/skills/security-robustness-check/SKILL.md).
