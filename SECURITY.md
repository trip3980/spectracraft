# Security Policy

## Scope

SpectraCraft processes untrusted local audio files (WAV), preset/session JSON files, DAW interchange bundles, optional C-ABI plugin host FFI calls (`--features plugin-ffi`), and optional localhost HTTP/Tauri IPC commands.

Security-sensitive areas include:
- `spectracraft-mono/src/plugin_host.rs` & `include/spectracraft_plugin.h` (C-ABI FFI null-pointer/size validation and panic boundaries)
- `spectracraft-mono/src/app_session.rs`, `daw_bridge.rs`, `report_export.rs`, `settings_store.rs`, `update_manager.rs` (atomic writes, path safety, bounded reads, update rollback)
- `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json` (WebView CSP, ACL capabilities, `ScopedHandleRegistry`)
- `server.ts` & `src/lib/serverSecurity.ts` (loopback default binding, Bearer auth in remote mode, Origin validation, disk quotas, file-handle leases)

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, use **GitHub Private Vulnerability Reporting** (Security Advisories) on this repository to submit:
1. Affected component(s) and file paths.
2. Reproduction steps or minimal proof-of-concept input (e.g., malformed WAV/JSON or FFI call sequence).
3. Impact assessment and any suggested mitigation.

Maintainers will acknowledge reports and coordinate a fix before public disclosure.

## Standing Checklist

All file-handling, IPC, FFI, and export changes are audited against [`SPECTRACRAFT_BIBLE.md`](./SPECTRACRAFT_BIBLE.md) Section 09 and [`.agents/skills/security-robustness-check/SKILL.md`](./.agents/skills/security-robustness-check/SKILL.md).
