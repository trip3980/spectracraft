# SpectraCraft: apply the native Rust integration handoff

Prepared: December 1, 2026. Package version: 1.0.0.

## Purpose

This package directs Google AI Studio to build integrated audio analysis, measurement, and fresh synthesis inside SpectraCraft's existing Rust engine. External audio projects provide research references. The requested implementation must belong to SpectraCraft, run through SpectraCraft's actual application paths, and remain understandable through repository documentation.

The package contains instructions and specifications. The package does not contain implemented DSP, executed product-test results, or qualified recordings. All new implementation phases start as `NOT_STARTED`; all product verification starts as `NOT_RUN`.

## Your architecture decision

SpectraCraft-owned Rust modules must perform the new processing. Do not introduce separate audio applications, shell projects, plugin wrappers, C++/Python bridges, embedded runtimes, subprocess processing services, or wholesale copies of another project's engine. Existing low-level Rust dependencies may remain; replacing working FFT, serialization, or file primitives would add unrelated work. New audio features must use SpectraCraft-owned data, errors, revision tracking, session persistence, and tests.

WORLD, Essentia, FunDSP, and ZERO PINK are research or product references under this handoff. No dependency installation follows merely from a project's inclusion in the reference list. ZERO PINK's public product pages do not establish a source-code reuse grant. The implementation must use independently written Rust based on documented methods, with appropriate method citations and preserved license obligations for any material actually reused.

## Start Google AI Studio

1. Open the existing SpectraCraft project with access to the current repository files.
2. Supply the ZIP contents, preserving relative paths. If archive upload is unavailable, supply the combined Markdown document and ask Google AI Studio to create the files identified by each `TARGET PATH` boundary.
3. Paste the complete contents of [GOOGLE_AI_STUDIO_PROMPT.md](GOOGLE_AI_STUDIO_PROMPT.md).
4. Ask Google AI Studio to start with Phase P0 and continue through the next unblocked implementation phases. Google AI Studio should report exact changed files, actual checks, and remaining blockers.

The upload method depends on the Google AI Studio surface. The package does not assume automatic ZIP extraction, repository synchronization, or automatic loading of `GEMINI.md`.

## Merge rules

- Place the reference documents under `docs/audio-integration/`.
- Merge [GEMINI_AUDIO_INTEGRATION_SNIPPET.md](GEMINI_AUDIO_INTEGRATION_SNIPPET.md) once into the existing root `GEMINI.md`. The snippet is additive, not a replacement file.
- Add one navigation link in the existing root `README.md` and, where appropriate, one supplement link in `SPECTRACRAFT_BIBLE.md`. Preserve the canonical specification, requirement IDs, existing sections, and unrelated local edits.
- Preserve `AUDIT_PROGRESS.md` history and verification evidence. Add integration entries or cross-references; do not reset previous remediation records.
- If an integration document already exists, compare content and status before merging. Never replace newer implementation records with this package's initial `NOT_STARTED` values.
- Check the proposed `SC-LIB-001` through `SC-LIB-018` namespace against current project IDs. The inspected Bible had no `SC-LIB-` prefix; a newer branch may differ.
- Preserve the original package manifest as an import receipt. After repository edits begin, the original manifest describes delivered bytes, not the evolving implementation.

The repository's canonical architecture remains authoritative. A genuine conflict should become a concrete recorded decision; unaffected work should continue. The user's native Rust requirement rules out the previously considered C++/Python integration route for this work.

## Current-source check

The inspected `main` commit was `3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e`. Google AI Studio must compare the actual branch, HEAD, local modifications, governing documents, and relevant source with that baseline before implementing changes. The source citations in [SOURCES.md](docs/audio-integration/SOURCES.md) are pinned for traceability, not instructions to revert a newer branch.

The document-preparation workspace also contained an older checkout with uncommitted changes to governing documents. That checkout was left unchanged. The receiving project should use the user's current working branch and preserve any local work.

## Resume a later session

Paste this instruction:

> Continue the SpectraCraft native Rust audio integration. Explicitly read the current project instructions, SPECTRACRAFT_SPEC.md, SPECTRACRAFT_BIBLE.md, PLATFORM.md, relevant AUDIT_PROGRESS.md entries, and docs/audio-integration/README.md, RECALL.md, STATUS.json, INTEGRATION_SPEC.md, IMPLEMENTATION_PLAN.md, DEPENDENCY_DECISIONS.md, and VERIFICATION_MATRIX.md. Compare actual HEAD and local changes with the recorded state. Preserve completed work and the native Rust requirement. Execute the next unblocked phase through working production code and focused checks. Update RECALL.md and STATUS.json with exact evidence and the next concrete action. Show clear diffs and distinguish implemented, tested, blocked, and unsupported behavior.

## Completion standard

A functioning capability must be reachable through the production Rust path, exercise actual input data, produce meaningful evidence or newly generated audio, survive save/reload, and have focused verification. A new directory, an unused trait, a mock report, a plugin bridge, or a successful build alone does not satisfy the handoff.

The final implementation report should identify the delivered capability, supported conditions, affected functions, test commands and results, recording provenance, listening status, remaining limitations, and rollback procedure.
