# SpectraCraft — Gemini CLI & Antigravity Project Guide

This repository hosts **SpectraCraft** (`spectracraft-mono/`), a native Rust desktop audio workstation and CLI/QA engine.

## Authoritative Project Rules

1. **Architecture & Invariants**: `/SPECTRACRAFT_SPEC.md` is authoritative. Never replace the native Rust workstation with a browser substitute and never alter the five-stage pipeline order:
   `Stage 1: Dry Regeneration -> Stage 2: Surgical Region Editing (dry only) -> Stage 3: Optional Microphone -> Stage 4: Optional Space/Room -> Stage 5: Optional Plugin Slot`.
2. **Working Rules & Enforcement Contract**: Follow `/SPECTRACRAFT_BIBLE.md` Sections 00–22 (`SC-*` requirement IDs) and maintain `/AUDIT_PROGRESS.md` as the implementation and evidence ledger. Keep edits minimal and clean (Section 00 Ponytail rules), preserve all nine invariants, never cut validation or audio/state tests, reconcile legacy gate rules with canonical Section 14 Candidate policy (`SC-GOV-04`), and end changes with one line stating what was skipped or left unchecked.
3. **Permanent Native-Rust-Only Rule** (`/SPECTRACRAFT_BIBLE.md` Section 01): SpectraCraft is a native Rust program only (`apps/spectracraft-gpui/` sole desktop, `src-tauri/` mobile-only, `spectracraft-mono/` UI-free core/CLI/plugin-host). Never add, restore, or extend any browser, React, Express, or TypeScript surface; always name the Rust files/modules and adapters changed.
4. **Standing Security & Robustness Checklist** (`/SPECTRACRAFT_BIBLE.md` Sections 09, 15, 16 & `.agents/skills/security-robustness-check/SKILL.md`): Run the Critical / High / Medium security and robustness checklist on any security, robustness, or pre-export audit and whenever new file-handling, upload, IPC, or export code is added. Prefer Rust for engine/IPC fixes, never alter Stage 1 physics or blind reporting, and record unavailable toolchain or platform checks as `NOT RUN` with the concrete missing prerequisite.
5. **Evidence & Resumable Handoff** (`/SPECTRACRAFT_BIBLE.md` Sections 10, 18, 19 & `/AUDIT_PROGRESS.md`): Keep implementation status (`Pending` / `In Progress` / `Implemented` / `Verified` / `Blocked`) separate from remediation verification (`PASS` / `FAIL` / `NOT RUN`). Never mark a finding `Verified` without passing observable acceptance evidence for the exact tested revision and surface.
6. **Permanent ArtCraft-First Governance Rule** (`/SPECTRACRAFT_BIBLE.md` Section 00 `SC-CRAFT-01`, `/CRAFT_LIBS_MAINTENANCE.md`, `/docs/audio-integration/RECALL.md` & `/AUDIT_PROGRESS.md`): Always inspect the pinned `storytold/craft-libs` (`e9331148a476be40bbef463848ad81d11f7d8913`) and sibling `storytold/craft-anything` (`43e0021289ee69ab641e5c24d32f6e13f21a1102`) repositories before generating new infrastructure. Reuse compatible headless `craft-*` crates (`craft-atomic`, `craft-settings` including `SettingsStore`, `PresetFolder`, and `Remembered`, `craft-midi`, `craft-pdf`, `craft-wordmodel`, `craft-docx` isolated behind `spectracraft-mono/src/report_export.rs` and `settings_store.rs`) before writing custom equivalents; keep audio-domain DSP, single-source performance evidence, and spectrogram/waveform geometry inside SpectraCraft-owned Rust adapters when upstream `craft-*` crates target other domains or `egui`. Strictly preserve Zed GPUI (`apps/spectracraft-gpui`) as the sole desktop UI and preserve existing dependency pins (`Cargo.lock`, `src-tauri/Cargo.lock`); never link `egui`/`eframe`-coupled crates (`craft-ui*`, `craft-window`, `craft-menu`, `craft-keymap`, `craft-layers`, `craft-timeline`, `craft-anything-ui-egui`).
7. **Permanent 10-Point GitHub Comparison Requirement** (`/SPECTRACRAFT_BIBLE.md` Section 00 & `/AUDIT_PROGRESS.md`): Before compiling or editing in any detached or exported workspace, compare the local tree against the live GitHub `main` repository (`https://github.com/trip3980/spectracraft`) across all 10 checkpoints: (1) latest GitHub `main` commit SHA, (2) latest GitHub Actions run ID and per-job outcomes, (3) exact local modified/added/deleted file list vs `HEAD`, (4) `Cargo.lock` and `src-tauri/Cargo.lock` SHA-256 parity, (5) `spectracraft-mono/SOURCE-SHA256.json` checked-in inventory verification via read-only `node scripts/verify-source-manifest.mjs` (explain every inventory change; never regenerate merely to clear a discrepancy), (6) `manifest.json`, `coverage-matrix.json`, and frozen `criteria.json` SHA-256 parity, (7) pinned `craft-libs` and `craft-anything` upstream commit inspection, (8) running `cargo`/`rustc` process and `/tmp` memory headroom check, (9) pre-edit recovery archive or diff patch preservation, and (10) explicit separation of verified local passes from failing or `NOT RUN` CI/platform/musical gates.
8. **Permanent Evidence-Preservation & Development Continuity (`SC-EVIDENCE-01` & `SC-CONTINUITY-01`)** (`/SPECTRACRAFT_BIBLE.md` Sections 00 & 10): Establish a verified, recoverable source checkpoint before modifying working code, maintain incremental recovery checkpoints (containing all 9 mandatory checkpoint items), never overwrite the last verified checkpoint with unverified code, and never delete generated WAV files, cue packets, failed experiments, intermediate measurements, baseline artifacts, or staged archives before completing all 6 preservation steps (durable destination, byte copy, SHA-256 verification, clean extraction check, ledger entry, redundant-only cleanup). Never claim recovery from a checksum or JSON summary alone, and never bundle restricted copyrighted recordings in public archives.
9. **Permanent Resource Management & 9-Step Anti-Stall Protocol (`SC-RESOURCE-01`)** (`/SPECTRACRAFT_BIBLE.md` Section 22): Inspect RAM, disk, running processes, and reusable `target/` artifacts before expensive runs; always set `CARGO_TARGET_DIR` outside synchronized `/app/applet` (e.g., `/tmp/spectracraft-target`); bound Cargo concurrency (`CARGO_BUILD_JOBS=2`); prefer targeted tests before full workspace suites; and apply the 9-step Anti-Stall Protocol on repeated/stalled failures instead of looping on identical commands or discarding verified work.
10. **Permanent Finding Classification, Strings-First Validation, Regression Protection & Living Roadmap (`SC-GOV-05`, `SC-VALIDATE-01`, `SC-REGRESS-01`, `SC-ROADMAP-01`)** (`/SPECTRACRAFT_BIBLE.md` Sections 10, 14, 19, 22; `/docs/audio-integration/PROTECTED_REGRESSION_REGISTRY.md`; `/docs/audio-integration/LIVING_ROADMAP.md`): Classify all significant findings under the 8-class taxonomy (`Mandatory requirement`, `Verified discovery`, `Development recommendation`, `Research hypothesis`, `Known limitation`, `Rejected approach`, `Protected improvement`, `Deferred development`). Validate one instrument family at one quality level at a time, starting with clean strings, requiring a repeatable pass against known reference values and freezing that result as a protected regression baseline before expanding to another family or quality level (`SC-VALIDATE-01`). Protect all verified acoustic baselines via the 13-step Mandatory Incremental Engineering Cycle (zero silent regressions, zero threshold weakening, zero instrument-specific hardcoded hacks; 4-way engine-vs-evaluator attribution required). Consult and update `LIVING_ROADMAP.md` before and after every campaign while deferring non-foundational `A1`/`NoteConsistency`/UI/Mic-Room/packaging/profile-matching expansions until neutral `A0` validation passes.
11. **Mandatory Research Startup & End-of-Session Continuity (`B1`–`B11`)** (`/SPECTRACRAFT_BIBLE.md` Section 14, `/docs/research/ACOUSTIC_RESEARCH_CHARTER.md`, `/docs/research/EXPERIMENT_REGISTRY.json`, `/docs/audio-integration/STATUS.json`, `/docs/audio-integration/RECALL.md`): At session start, read Bible principles **`B1`–`B11`**, the compact active checkpoint (`STATUS.json` & `RECALL.md`), and the canonical research record (`ACOUSTIC_RESEARCH_CHARTER.md`). At session end, update evidence, `EXPERIMENT_REGISTRY.json`, `STATUS.json`/`RECALL.md`, `AUDIT_PROGRESS.md`, and the exact next executable action, and run `node scripts/verify-research-docs.mjs` plus read-only `node scripts/verify-source-manifest.mjs`.



## Installed Agent Skills (`.agents/skills/`)

Project-local skills are installed in copy mode via `skills.sh` and pinned in `skills-lock.json` for **Gemini CLI** and **Antigravity**:

- **SpectraCraft standing skill** (repository-local):
  `security-robustness-check` (`.agents/skills/security-robustness-check/SKILL.md`)
- **obra/superpowers** (MIT License — `https://github.com/obra/superpowers`):
  `systematic-debugging`, `test-driven-development`, `verification-before-completion`, `requesting-code-review`, `subagent-driven-development`
- **trailofbits/skills** (CC BY-SA 4.0 License — `https://github.com/trailofbits/skills`):
  `rust-review`, `dimensional-analysis`, `property-based-testing`, `differential-review`, `spec-to-code-compliance`
- **full-stack-skills/rust-skills** (Apache-2.0 License — `https://github.com/full-stack-skills/rust-skills`):
  `rust-stable`, `rust-api-design`, `rust-testing`, `rust-style-clippy`, `rust-code-review`

### Host Compatibility Notes

- **Google AI Studio Build**: Does not automatically discover workspace `.agents/skills/` files; apply the workflows manually or run them from Gemini CLI / Antigravity.
- **Gemini CLI / Antigravity**: Discover `.agents/skills/<name>/SKILL.md` automatically. Restore from lockfile with `npx skills experimental_install`. For full upstream Superpowers extension hooks, users may also run `gemini extensions install https://github.com/obra/superpowers` or `agy plugin install https://github.com/obra/superpowers`.
- **Trail of Bits Claude/Codex Plugin Caveats**:
  - `rust-review` references plugin-level `scripts/*.py`, `prompts/`, and `agents/*.md` outside `skills/rust-review/` that are not copied by `skills.sh`; use its `SKILL.md` checklist in single-agent mode or install the full plugin in Claude Code.
  - `subagent-driven-development`, `requesting-code-review`, `dimensional-analysis`, and `spec-to-code-compliance` assume subagent dispatch; in single-agent environments without subagent tools, execute their steps sequentially in-context and note the adaptation.

## Standard Rust Verification Commands

```bash
cargo test --locked --offline
cargo test --locked --offline -p spectracraft-mono --lib --no-default-features --features plugin-ffi plugin_host
cargo clippy --locked --offline --lib --bins --tests
cargo fmt --all --check

# Sole Native GPUI Desktop (Windows/Linux/macOS; opt-in workspace member, Rust 1.100.0)
cargo test --locked -p spectracraft-gpui
cargo clippy --locked -p spectracraft-gpui --all-targets -- -D warnings
cargo fmt -p spectracraft-gpui -- --check
```

## Native Rust audio integration

For built-in analysis, measurement, reconstruction, or DSP work, explicitly read the current project instructions, `SPECTRACRAFT_SPEC.md`, `SPECTRACRAFT_BIBLE.md`, `PLATFORM.md`, and relevant `AUDIT_PROGRESS.md` entries. Then read `docs/audio-integration/README.md`, `RECALL.md`, `STATUS.json`, `INTEGRATION_SPEC.md`, the relevant `IMPLEMENTATION_PLAN.md` phase, `DEPENDENCY_DECISIONS.md`, and `VERIFICATION_MATRIX.md`.

Implement the new algorithms as SpectraCraft-owned Rust modules inside the existing engine. External projects supply research references; this work must not introduce shell projects, foreign audio applications, plugin hosting, Python/C++ bridges, embedded runtimes, subprocess backends, or wholesale vendoring. Preserve established low-level Rust dependencies unless a specific verified need requires a change. Keep the existing optional Stage 5 architecture unchanged unless the active phase specifically requires a narrow correction.

Confirm the actual branch, HEAD, and local modifications before trusting recorded status. Preserve single-source operation, immutable evidence and revisions, fresh synthesis, dry-first review, dry-only surgical editing, independent bypass, and revision-bound human approval. Exclude original PCM, source phase, sampled attacks, copied residual audio, and encoded waveform fragments from synthesis-facing data and generated outputs.

Route desktop, engine, CLI, and qualification through the same Rust processing functions. Keep expensive work outside GPUI rendering and audio callbacks. Require a functioning application path with focused tests; empty modules, unconnected abstractions, synthetic substitutes for missing recordings, and compilation alone do not establish completion.

After meaningful changes, update the integration status and recall records with exact source identity, actual evidence, limitations, and the next concrete action. Preserve existing audit history and unrelated changes. Repository records provide explicit context for future sessions; automatic discovery or permanent conversational memory must not be assumed.
