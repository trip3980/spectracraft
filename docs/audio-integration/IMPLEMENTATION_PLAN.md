# Native Rust implementation plan

Status: all phases NOT_STARTED; all product checks NOT_RUN in this handoff.

The implementer must inspect the current repository before using file names or function locations below. The pinned baseline provides orientation, not a replacement for current source. Existing source references appear in [SOURCES.md](SOURCES.md).

## Execution rules

Deliver small, reviewable changes through the existing Rust core. Complete each capability through real application calls and focused verification. Keep independent work moving when a recording, hardware target, or SDK blocks another check. Record incomplete evidence honestly; do not declare a blocked phase passed.

Avoid unrelated refactors, dependency upgrades, application shells, adapter-only packages, broad trait hierarchies, plugin registries, and duplicated algorithms. A new internal module must contain useful processing code and have a production caller. Preserve existing user changes and prior audit history.

Each phase update must include: exact source state, affected files/functions, implementation outcome, executed commands, evidence paths, remaining limitations, and the next action. Full diffs or full updated files must accompany the implementation report.

## P0 — Reconcile the source and establish a usable baseline

**Requirements:** SC-LIB-001, SC-LIB-002, SC-LIB-015, SC-LIB-017.

**Inspect:** root project instructions, `GEMINI.md`, `SPECTRACRAFT_SPEC.md`, `SPECTRACRAFT_BIBLE.md`, `PLATFORM.md`, `AUDIT_PROGRESS.md`, root and package Cargo manifests/lockfiles/toolchains, `.github/workflows/desktop-ci.yml`, `spectracraft-mono/SOURCE-SHA256.json`, and the source-qualification protocol/manifests/criteria.

**Changes:** import these documents under `docs/audio-integration/`; merge the additive `GEMINI.md` snippet; add navigation links without replacing governing files. Update the integration status with actual HEAD and local changes. Preserve any existing integration progress when importing a newer package.

**Work:**

1. Record branch, commit, working-tree changes, available Rust toolchains, target platform, and applicable feature sets.
2. Confirm the current production and qualification analysis calls, evidence serialization, worker publication guards, GPUI request/result path, and existing measurement consumers.
3. Run available core baseline gates. Diagnose GPUI build failures on a supported toolchain; fix only reproduced blockers that prevent this work. Do not repeat obsolete audit claims as current findings.
4. Confirm the source manifest update procedure and preserve exact pins unless a specific phase requires a justified change.
5. Record baseline failures separately from regressions introduced later. Do not regenerate hashes merely to conceal unexpected file changes.

**Success:** the documents are merged safely; actual source/toolchain identity is recorded; usable core gates have executed; blockers have exact commands and errors; the common processing path is mapped. A missing desktop SDK may block desktop verification while core implementation continues.

**Rollback:** remove only newly imported documentation and additive navigation/snippet changes from this phase. Keep pre-existing files, audit history, user edits, and captured evidence. Any necessary build fix should have a separate reviewable diff.

## P1 — Make production and qualification share real Rust processing

**Requirements:** SC-LIB-002 through SC-LIB-008, SC-LIB-013, SC-LIB-016, SC-LIB-018.

**Primary files:** `spectracraft-mono/src/reperform.rs`, `app_jobs.rs`, `pipeline.rs`, `app_session.rs`, `source_qualification.rs`, `lib.rs`, and `src/bin/spectracraft-qa.rs`. Inspect existing core/desktop tests before adding focused regressions.

**Observed starting point:** desktop `DryRegen` and `AudioPipelineEngine::regenerate_dry_from_reference` call `analyze_guitar`; qualification calls `analyze_for_source`. Existing source dispatch also maps several families to the guitar analyzer. These observations must be rechecked on current HEAD.

**Work:**

1. Make the existing source-aware entry point the common production route after validating the dispatch logic. Do not connect a known-bad dispatcher merely to achieve code sharing.
2. Add regressions around existing low-register and transient boundaries: bass fundamentals such as 41.2 and 55 Hz; bowed examples above a low-register preset; percussion at frame zero; quiet notes; silence; end-of-buffer attacks; and supported guitar chords/ringing. Use tests that examine behavior, not only enum labels.
3. Keep source-family display labels separate from implemented analysis capability. Preserve explicit unsupported/uncertain handling and record the actual analyzer/configuration.
4. Separate evidence extraction from source voicing and synthesis reuse. Changing a rendering setting must resynthesize from existing evidence without silently reanalyzing the original.
5. Extend owned serialization and provenance only where required. Prefer a compatible versioned envelope or migration over a wholesale rewrite of `Performance` and sessions. Define an allowlist for synthesis-facing fields and reject malformed, oversized, or inconsistent data.
6. Carry evidence identity and producing configuration through `CompletionGuard`, jobs, immutable artifact publication, persistence, and cache keys. Reuse the current lifecycle rather than creating another session controller.
7. Complete an existing-source path from import to evidence serialization, fresh rendering, guarded publication, playback/comparison, and export. Keep original monitoring isolated.

**Focused verification:** V01–V07, V09–V12, V15, V16. Compare actual produced evidence and rendering parameters across desktop-job, engine, CLI, and qualification entry points. Preserve independent annotations and musical scoring: common-path agreement does not establish reconstruction accuracy, and the analyzer's own estimates must not become expected answers. Confirm voicing changes preserve evidence hashes. Confirm stale completions cannot publish.

**Success:** production and qualification use the same implementation and effective parameters; the source-free round trip works; a supported source completes the real application workflow; historical valid sessions remain readable or have a precise migration path.

**Rollback:** revert the routing/model increment as a unit, preserving original assets and immutable artifacts. Never load a new evidence schema into an older reader silently. Retain previous valid rendered artifacts for review; expose an explicit unsupported-version result where an older implementation cannot reconstruct a newer session.

## P2 — Deliver integrated native measurements

**Requirements:** SC-LIB-001, SC-LIB-007 through SC-LIB-013, SC-LIB-016, SC-LIB-018.

**Primary files:** `spectracraft-mono/src/metrics.rs`, `technical_report.rs`, `bench.rs`, `app_jobs.rs`, `app_session.rs`, `visualization.rs`, `lib.rs`, `spectracraft-mono/Cargo.toml`; GPUI `bridge.rs`, `inspector.rs`, and `app.rs`. Change `audio_canvas.rs` only when the existing visualization requires a narrow connection.

**Work:**

1. Reuse existing peak, envelope, spectrum, and report calculations where correct. Establish one owned result structure tied to the measured artifact/revision and analysis settings.
2. Expose sample peak, RMS/envelope, and spectral distribution with documented units, windowing, rate, channel semantics, and validity status. Add validated loudness/true peak through the existing Rust `ebur128` dependency when the active configuration supports the capability.
3. Keep `ebur128` feature wiring narrow. The current dependency is optional under `bench`; enabling unrelated archive/XML tooling solely for desktop metering is unnecessary. Preserve bench behavior while selecting a focused measurement feature or another justified narrow arrangement. Do not add a C loudness bridge or a second implementation by default.
4. Run measurement on the shared worker path and cache results by immutable audio/configuration identity. Avoid rescanning a full recording on each repaint or cursor update.
5. Connect actual results to an existing GPUI inspector/report area, core report output, and save/reload behavior. Render insufficient-duration/silence/unsupported states clearly. A placeholder meter does not satisfy this phase.
6. Keep measurement observational. Reference curves and optional audition loudness matching must remain separate from measured values and processing settings. Do not normalize stored audio automatically.

**Focused verification:** V02, V06–V11, V13, V15–V17. Use known signals and available official EBU test material for the claimed loudness scope. Verify that display interaction leaves audio hashes, active revision, and evidence unchanged. Verify no unintended seek, restart, pause, rate change, or transport discontinuity. The paused playhead remains unchanged; active playback advances normally according to the audio clock.

**Success:** a real imported or generated artifact produces meaningful measurements through the Rust core; GPUI displays those results; reports and persisted state retain identity; invalid inputs yield honest results; opening or refreshing the display causes no audio mutation.

**Rollback:** remove the new measurement exposure and narrow feature wiring while retaining prior report behavior. Preserve audio artifacts and session fields that remain readable. Do not couple rollback to a global dependency upgrade.

## P3 — Implement the first SpectraCraft-owned voice reconstruction increment

**Requirements:** SC-LIB-001 through SC-LIB-018.

**Primary files:** `spectracraft-mono/src/reperform.rs`, `harmonic.rs`, `dsp.rs`, `studio_catalog.rs`, `source_qualification.rs`, `lib.rs`; the existing session/job/pipeline boundaries from P1; recorded-source manifests/criteria and focused tests. Add `spectracraft-mono/src/voice_analysis.rs` or `voice_synthesis.rs` only if cohesive implementations warrant separate modules. These proposed names do not authorize empty files.

**Scope:** one solo voice with a declared initial signal range and supported voiced/unvoiced conditions. Male and female catalog labels must share evidence-based analysis where appropriate. Gender labels must not hard-code valid pitch. Ensemble material and unsupported polyphonic conditions remain explicit limitations.

**Work:**

1. Write a short method decision inside `DEPENDENCY_DECISIONS.md`: mathematical representation, cited primary sources, assumptions, expected limitations, selected evaluation cases, and success measures frozen before held-out evaluation.
2. Implement actual Rust estimation of supported pitch/voicing, time-varying amplitude and spectral envelopes, and supported aperiodic/noise characteristics. Preserve uncertainty and competing explanations. WORLD and spectral-modeling publications provide research context; do not call or port whole foreign engines.
3. Implement fresh Rust synthesis from the owned representation: continuous generated phase, measured trajectories, independently generated shaped noise, controlled excitation/envelopes, rate-aware band limiting, and correct duration/window normalization. Avoid replacing every source with a preset oscillator or generic noise tail.
4. Keep measurements that the current algorithm cannot support explicitly unresolved. Do not invent formants, consonants, note labels, or historical microphone information merely because a renderer can produce plausible audio.
5. Wire the capability into the shared route and existing source selection. Publish the resulting dry revision through the current session guard. Support saved-parameter rendering, playback, comparison, export, Undo, and reload through the actual application.
6. Preserve Candidate versus approved status. An experimental output may remain inspectable under the existing policy; human listening approval must remain bound to the reviewed revision.

**Focused verification:** V01–V18, scoped to the claimed capability. Test low/high register, sustained vowels, transitions, consonants/breath, vibrato/glides, silence, short inputs, quiet endings, and rate boundaries. Use licensed real recordings with provenance and held-out cases; retain synthetic controls separately.

**Success:** a genuine voice recording traverses analysis, serialization, fresh synthesis, session publication, playback, export, and reload without original waveform/phase/residual reuse. Implementation tests pass for the declared scope. Qualification requires the applicable technical, musical, and human evidence; compilation does not establish voice quality.

**Rollback:** keep previous artifacts and the prior verified implementation available for explicit comparison. Disable new capability selection without deleting evidence. Refuse unsupported saved implementation versions clearly; never silently substitute the guitar analyzer or original audio.

## P4 — Expand instrument coverage through separate qualified increments

**Requirements:** SC-LIB-003 through SC-LIB-008, SC-LIB-010, SC-LIB-014 through SC-LIB-018.

**Primary files:** `reperform.rs`, relevant existing `harmonic.rs`, `string_state.rs`, `attack_guard.rs`, `continuation.rs`, `shape_profile.rs`, `reference_profiles.rs`, `studio_catalog.rs`, and `source_qualification.rs`; source catalog and qualification assets; `scripts/generate-source-qualification-matrix.mjs`; focused integration tests. New files require a concrete cohesive responsibility and production use.

**Work:**

1. Regenerate coverage from the current catalog. Keep source-profile IDs, display families, renderer classes, implemented analysis capabilities, tested conditions, and qualification status distinct.
2. Requalify the existing guitar path on traceable recordings and preserve chords, repicks, dynamics, and overlapping ringing. A previous guitar report remains historical evidence until the recording, method, criteria, and current implementation are identified.
3. Extend low-register/plucked and bowed-string behavior using actual register and articulation evidence. Avoid a shared cutoff that suppresses valid viola or upper-register content.
4. Extend woodwind and brass behavior with sustained/transition envelopes, breath/noise characterization, vibrato, and appropriate ambiguity handling. A successful voice analyzer does not automatically qualify these families.
5. Handle keyboards, pitched percussion, and unpitched percussion according to actual structure. Bells and struck strings may need inharmonic partials; percussion needs ghost notes and frame-boundary coverage; chords need concurrent trajectories. Do not force every case into one fundamental-frequency track.
6. Implement one narrowly scoped capability at a time through the existing shared path, measure against frozen criteria, and retain regressions. Keep ensemble or other unimplemented structures explicitly unsupported until actual implementation and qualification exist.

**Focused verification:** V01–V07, V10–V18 for each declared increment. Use separate development and held-out recordings with meaningful diversity of player, register, articulation, dynamics, and recording condition. Do not claim universal support from one recording per family.

**Success:** each claimed increment has working Rust processing, a current catalog mapping, exact production-path tests, and traceable qualification evidence. Untested or unsupported rows remain visible. The phase status must name the completed scope; a partially covered catalog must not be described as fully qualified.

**Rollback:** revert only the affected capability selection/implementation increment. Preserve its evidence and results for diagnosis. Retain unaffected qualified families and avoid recategorizing failed cases merely to improve the pass count.

## P5 — Verify persistence, responsiveness, and release scope

**Requirements:** SC-LIB-007 through SC-LIB-018.

**Primary files:** `app_session.rs`, `app_jobs.rs`, `pipeline.rs`, `workspace.rs`, `migration.rs`, `report_export.rs`, `visualization.rs`, existing GPUI bridge/transport, applicable CI workflows, `SOURCE-SHA256.json`, and the integration/audit records. Touch `src-tauri` or browser files only for a concrete shared-contract compatibility need.

**Work:**

1. Exercise cancellation, overlapping jobs, source replacement, Undo/redo, failed loads, cache eviction, save/reload, and unavailable implementation versions. Verify terminal job status and reject stale completions.
2. Measure representative short/long files for processing time, peak memory, serialized parameter size, cache behavior, and cancellation response. State the tested hardware, build, rates, channels, and durations. Fix identified bottlenecks without a broad architecture rewrite.
3. Confirm core and `plugin-ffi` dependency isolation. Test GPUI on the supported host. Record other platform/device results accurately rather than extrapolating a desktop pass to mobile audio.
4. Update source fingerprints using the existing repository procedure after reviewing the final changed-file set. Preserve frozen musical criteria and unrelated dependency pins.
5. Assemble an evidence record and short actual-use demonstration for each shipped capability. Update the README/help only where user-visible behavior changed. Record explicit supported conditions and remaining Candidate/unsupported cases.

**Focused verification:** V01–V18 as applicable to shipped scope, plus existing affected test suites and CI gates. Rerun affected checks after the final relevant change. Do not repeat unrelated expensive tests without a concrete remaining risk.

**Success:** delivered functions are reachable and tested; sessions remain coherent; known limitations are visible; release claims match actual evidence; recall/status records identify the exact implementation state and next task.

**Rollback:** disable a new capability or revert its small implementation commits while preserving original assets, saved evidence, prior generated revisions, and project readability. Record rollback consequences for newly written schemas and settings before release.

## Work outside the initial implementation scope

Whole-application ports, new UI frameworks, replacement plugin hosts, foreign-language processing bridges, universal automatic mastering, new room-physics claims, and broad automatic corrective EQ remain outside this handoff. A future built-in effect should be a separate narrow Rust increment in an appropriate existing stage, with explicit input/output, bypass, revision, selection, and verification contracts.
