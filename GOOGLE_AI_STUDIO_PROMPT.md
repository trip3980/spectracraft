# Google AI Studio implementation prompt: SpectraCraft native Rust audio

Work in the existing repository: https://github.com/trip3980/spectracraft.

Implement integrated audio measurement, performance analysis, and fresh resynthesis inside SpectraCraft's existing Rust engine. Deliver working code and focused verification through the actual application. The supplied handoff documents define the intended scope and durable restart context.

## Required architecture

The user requires SpectraCraft-owned Rust processing, with clean unified integration into the current engine. External audio projects provide research references for methods and behavior. Do not create a shell project, wrap another audio application, install a foreign processing engine, introduce C++/Python bridges or embedded runtimes, add subprocess DSP services, replace the program with a plugin host, or vendor an entire project.

Write the needed algorithms in Rust using SpectraCraft-owned data, errors, revisions, persistence, and tests. Retain existing low-level Rust primitives such as RustFFT, Hound, serde, and craft utilities. A new small Rust dependency requires a demonstrated gap, narrow features, an exact pin, and recorded rationale; the default plan adds no DSP framework.

WORLD and spectral-modeling research may inform a method. Essentia and FunDSP may inform representations or component design. ZERO PINK may inform useful measurement workflows. None of those references automatically authorizes a dependency, source copy, branded UI copy, or application port. Independently implement published methods and document provenance. A language translation does not erase upstream attribution or license obligations.

## Inspect before editing

Read current project instructions, `GEMINI.md`, `SPECTRACRAFT_SPEC.md`, `SPECTRACRAFT_BIBLE.md`, `PLATFORM.md`, relevant `AUDIT_PROGRESS.md` entries, root/package manifests and lockfiles, toolchain files, and applicable CI workflows.

Read the supplied `APPLY_INSTRUCTIONS.md`, then `docs/audio-integration/README.md`, `RECALL.md`, `STATUS.json`, `INTEGRATION_SPEC.md`, `IMPLEMENTATION_PLAN.md`, `DEPENDENCY_DECISIONS.md`, `VERIFICATION_MATRIX.md`, and `SOURCES.md`.

Record actual branch, HEAD, and local changes. The inspected baseline was `3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e`; a newer branch may differ. Preserve user edits, canonical requirements, completed remediation, and existing evidence. Import documents additively and merge the supplied `GEMINI_AUDIO_INTEGRATION_SNIPPET.md` once into the existing guide. Do not overwrite newer status with the handoff's initial values.

At the inspected baseline, `app_jobs.rs` and `pipeline.rs` call `analyze_guitar`, while qualification calls `analyze_for_source`. Several catalog families share the guitar-pitched capability. Verify these observations before changing code. A catalog label is not evidence of a distinct implemented analyzer or qualified source family.

## Invariants that every change must preserve

1. Keep the current five-stage order: generated dry, surgical editing of generated dry, microphone, room, existing optional Stage 5 slot. Keep core/default and `plugin-ffi` UI-free and device-free. GPUI remains the desktop presentation layer.
2. Preserve one source per work unit, including valid chords, concurrent partials, repeated attacks, and overlapping ringing. A solo-voice algorithm must not redefine all sources as monophonic.
3. Keep measured evidence immutable and separate from editable rendering instructions. Voicing/downstream changes preserve evidence identity; explicit reanalysis creates a new evidence revision.
4. Generate all processing output from approved parameters. Exclude original PCM, original phase, sampled attacks, copied residuals, encoded waveform fragments, and source-opening capabilities from synthesis-facing data. Original playback remains isolated monitoring.
5. Preserve original bytes, format metadata, integer-frame timeline bounds, explicit conversion derivatives, exact full-render duration, documented latency/tails, and immutable output buffers with provenance.
6. Reuse existing `AppSession`, job runner, artifact, completion-guard, and atomic-save facilities. Reject canceled, stale, superseded, or mismatched results. Preserve producing configuration and parent identity.
7. Keep expensive processing outside GPUI rendering and audio callbacks. Display actions and measurement refresh must not alter audio, evidence, DSP settings, or render fingerprints. Display interactions must not seek, restart, pause, change playback rate, or disrupt transport. The paused playhead remains unchanged; active playback advances normally according to the audio clock.
8. Preserve independent bypass and dry-only localized edits. Samples outside an accepted Stage 2 selection remain bit-identical. No fallback or bypass may substitute original audio.
9. Preserve uncertainty and unsupported states. Do not replace measured evidence with presets or profile expectations. Do not infer pitch limits from male/female labels.
10. Keep qualification honest. Synthetic controls, real recordings, held-out evaluation, and human review are separate evidence classes. Missing recordings are BLOCKED, missing listening is NOT RUN, and failed or unimplemented claimed capabilities remain failures under the current protocol.

## Execute these phases in order

### P0 — Baseline and safe document import

Inspect source and actual toolchains; merge the documents and navigation safely; run available baseline gates; record concrete blockers and current call paths. Change only reproduced build blockers that prevent this work, with small separate diffs. Preserve current pins and tests.

**Success:** actual source identity and baseline outcomes are recorded, existing work is preserved, and the next processing change is concrete. **Rollback:** remove only this phase's additive files/snippets; retain prior history and evidence.

### P1 — Shared Rust processing and evidence

Work primarily in `spectracraft-mono/src/reperform.rs`, `app_jobs.rs`, `pipeline.rs`, `app_session.rs`, `source_qualification.rs`, `lib.rs`, and `src/bin/spectracraft-qa.rs`.

Unify desktop, engine, CLI, and qualification on the same source-aware implementation and effective configuration. Preserve independent annotations and musical scoring; expected pitch, voicing, onset, or quality labels must not come from the analyzer under test. Common-path agreement establishes integration consistency, not reconstruction accuracy. Validate dispatch behavior before routing all callers through that implementation. Cover low-register bass, bowed upper-register cases, frame-zero percussion, quiet notes, supported guitar chords, and ringing. Separate measured evidence reuse from rendering changes. Add only necessary versioned owned data and compatible persistence. Complete a working existing-source path through import, parameter serialization, fresh synthesis, immutable publication, playback/comparison, and export.

**Success:** production and qualification agree, source-free rendering works, rendering-only changes preserve evidence, and stale jobs cannot publish. **Rollback:** revert the small routing/schema increment while retaining artifacts and explicit version handling; never silently reinterpret a new schema.

### P2 — Native measurement capability

Work primarily in `metrics.rs`, `technical_report.rs`, `bench.rs`, `app_jobs.rs`, `app_session.rs`, `visualization.rs`, the core manifest, and existing GPUI `bridge.rs`, `inspector.rs`, and `app.rs`.

Reuse correct existing calculations. Expose real peak, RMS/envelope, spectrum, and supported loudness/true-peak results with explicit units and validity. The existing Rust `ebur128` dependency is currently optional under `bench`; use narrow feature wiring instead of pulling unrelated bench tooling into normal measurement. Tie results to immutable artifact identity, calculate on workers, and connect actual results to GPUI/report/persistence consumers. Keep reference curves and audition gain separate from raw measurements. Do not normalize stored audio automatically.

**Success:** real data produces validated results visible in the application without audio mutation or repaint-time DSP. **Rollback:** remove the narrow exposure/feature change while preserving earlier report and session behavior.

### P3 — First owned Rust voice reconstruction

Extend `reperform.rs`, `harmonic.rs`, `dsp.rs`, `studio_catalog.rs`, qualification, and existing session/job boundaries. Add a focused `voice_analysis.rs` or `voice_synthesis.rs` only when actual cohesive code warrants a new module.

Select and document a scoped solo-voice method before coding. Implement genuine pitch/voicing and time-varying amplitude/spectral/noise analysis, then fresh Rust synthesis with continuous generated phase, independent seeded noise, rate-aware band limiting, correct timing, and preserved uncertainty. Do not implement a generic preset disguised as reconstruction. No WORLD/Essentia runtime, FFI, or whole-project port is allowed.

Connect the implementation to the actual source-selection, worker, playback, export, and save/reload flows. Cover low/high registers, voiced/unvoiced transitions, consonants/breath, vibrato/glides, silence, and quiet endings within the declared scope. Keep experimental Candidate state separate from revision-bound approval.

**Success:** a real recording completes the full parameter-only reconstruction workflow; applicable engineering tests pass; qualification claims have recording and human evidence. **Rollback:** disable new selection while retaining prior artifacts, evidence, and explicit implementation-version compatibility.

### P4 — Separate instrument-family increments

Use the current catalog and existing `reperform`, `harmonic`, string/attack/continuation/profile modules, qualification assets, and coverage generator. Preserve guitar as a traceable regression baseline. Extend plucked/bass, bowed strings, woodwinds/brass, keyboards/pitched percussion, and unpitched percussion one scoped increment at a time. Implement actual structure-specific behavior; do not route every family through an unchanged guitar or voice algorithm and rename the result.

Generate coverage from the real catalog and distinguish source-profile, display family, renderer class, implemented analysis capability, and tested conditions. Keep ensembles and unsupported structures explicit. Maintain held-out recordings and frozen criteria.

**Success:** each claimed increment has working Rust code and current scope-specific evidence; incomplete catalog coverage remains visible. **Rollback:** revert only the affected capability increment, preserving unaffected implementations and diagnostic evidence.

### P5 — Lifecycle, resource, and release verification

Verify session/job/pipeline persistence and migration, report/export, visualization, GPUI bridge/transport, affected CI, and source fingerprints. Exercise overlapping requests, cancellation, Undo, source replacement, save/reload, cache eviction, and missing implementation versions. Measure runtime, memory, parameter size, and cancellation response on declared hardware and inputs. Confirm feature isolation and actual host-platform behavior.

**Success:** every released claim matches reachable code and retained evidence; sessions remain coherent; limitations and next actions are current. **Rollback:** disable or revert a small capability change while retaining originals, evidence, rendered revisions, and readable projects.

## Verification and evidence

Follow all applicable V01–V18 checks in `VERIFICATION_MATRIX.md`. Use focused Rust tests and existing suites. Required checks include parameter-only rendering in a fresh Rust test process, schema inspection for disguised source data, exact timing/frame accounting, common-path consistency, evidence immutability, stale-result rejection, stage bypass/edit bounds, display isolation, save/reload, deterministic seeds, and real application use.

Use the current declared toolchains and verify current CLI usage. Typical baseline commands are:

```bash
cargo test --locked -p spectracraft-mono --lib --tests
cargo check --locked -p spectracraft-mono --no-default-features --features plugin-ffi
cargo test --locked -p spectracraft-mono --features bench
cargo check --locked -p spectracraft-gpui
cargo test --locked -p spectracraft-gpui
cargo fmt --all -- --check
node scripts/verify-source-manifest.mjs
```

Run affected Clippy/CI gates and actual recorded-source qualification cases. Preserve frozen criteria; do not lower thresholds, hide failures, remove tests, use synthetic replacements for missing recordings, or label an unavailable host check PASS. Keep any new processing implementation outside the audio callback until callback safety has separate evidence.

## Completion and recall

Continue all unblocked work within the phase plan. Record concrete missing tools, recordings, SDKs, or review evidence and proceed with independent work. Do not stop at a proposal, empty module, unused trait, placeholder output, borrowed wrapper, or build-only success.

After meaningful changes, update `docs/audio-integration/STATUS.json` and `RECALL.md` together, increment the record revision, and preserve audit history. Record implementation separately from verification, with tested commit/diff identity, command, input hashes, platform/features, outcome, and retained evidence paths. End the recall file with one concrete next action.

Return full diffs or complete updated files, a concise phase-by-phase result, actual commands and results, supported source conditions, remaining failures/blockers, and rollback notes. Do not claim broad source-family quality or human approval without evidence. Keep the implementation minimal, integrated, and reviewable.
