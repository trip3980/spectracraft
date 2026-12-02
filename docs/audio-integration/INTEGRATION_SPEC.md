# SpectraCraft native Rust audio integration specification

Version 1.0.0 · December 1, 2026 · Status: proposed implementation contract.

## 1. Outcome and scope

SpectraCraft will gain better measurement, performance analysis, and fresh-signal reconstruction through SpectraCraft-owned Rust code. The first deliverables must improve the existing engine and complete a working application path. External projects inform methods and evaluation; external applications do not become runtime dependencies.

The implementation must preserve the five existing stages: dry regeneration, surgical editing of generated dry audio, optional microphone, optional room, and the existing optional Stage 5 slot. The new capabilities are built-in engine functions. The work does not require a new plugin host, application framework, processing server, or second session model.

The initial reconstruction target is one explicitly scoped voice capability after the common routing and measurement work. Later source-family work proceeds through individually qualified increments. Existing guitar behavior remains a regression baseline, subject to current-source and real-recording verification. A prior guitar test does not qualify other instruments.

Sources: [R1–R4, R7–R10](SOURCES.md). These references establish existing architecture; the requirements below define proposed changes.

## 2. Verified integration points

The inspected baseline is main commit `3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e`. The implementer must recheck newer source before applying these observations.

| Existing area | Observed role | Required integration direction |
| --- | --- | --- |
| `spectracraft-mono/src/reperform.rs` | `Performance`, note/shape data, evidence classifications, source-capability selection, analysis and dry synthesis | Extend the existing model and actual algorithms with versioned owned data where necessary |
| `spectracraft-mono/src/app_jobs.rs` | Background desktop jobs; `DryRegen` currently calls `analyze_guitar` | Use the common source-aware route and separate reusable evidence from rendering |
| `spectracraft-mono/src/pipeline.rs` | UI-free reusable engine; regeneration currently calls `analyze_guitar` | Use the same analysis and synthesis route as qualification |
| `spectracraft-mono/src/source_qualification.rs` | Recorded-source qualification currently calls `analyze_for_source` | Verify the production implementation with matching settings and identities |
| `spectracraft-mono/src/app_session.rs` | Session state, immutable audio artifacts, completion guards | Preserve publication authority and evidence/render lineage |
| `metrics.rs`, `technical_report.rs`, `bench.rs` | Existing measurements and reports; optional `ebur128` integration in bench | Reuse numerical functions and expose shared structured measurement results |
| `visualization.rs` and GPUI `audio_canvas.rs` | Prepared visualization data and GPU presentation | Render completed results; keep DSP outside GPUI views |
| `apps/spectracraft-gpui/src/{app,bridge,inspector,transport}.rs` | Desktop orchestration, worker bridge, controls, playback | Connect new capability through the existing workflow and guarded state |

The current `SourceAnalysisCapability` enum has guitar-pitched, low-register bass, unpitched percussion, and unsupported variants. Several catalog families map to the guitar analyzer. A display catalog entry therefore cannot establish an independently implemented or qualified analyzer. Sources: [R7–R10](SOURCES.md).

## 3. Required architecture

The processing path has four distinct responsibilities: measurement from the source, immutable evidence, editable rendering instructions, and generated output. GPUI displays results and sends commands through the existing application boundary.

```mermaid
flowchart TD
    O["Original asset"] --> A["Rust analysis"]
    A --> E["Immutable evidence"]
    E --> C["Rendering instructions"]
    C --> S["Rust synthesis"]
    S --> D["Generated dry revision"]
    D --> P["Existing stages 2–5"]
    O --> M["Read-only measurements"]
    D --> M
    M --> U["GPUI presentation"]
    O --> I["Isolated original monitoring"]
```

The arrows describe authorized data flow. The synthesis boundary has no original-audio input. Original monitoring is separate from processing. Measurement and presentation results do not feed automatic corrections into rendering.

### SC-LIB-001 — Native implementation ownership

Implement new algorithms as ordinary SpectraCraft-owned Rust modules in `spectracraft-mono`. Prefer extending existing modules; add a focused module only when the responsibility merits a separate file. Keep the root workspace and `craft-libs` integration intact.

Do not introduce foreign audio executables, shell projects, plugin hosting for the new capabilities, C++/Python bridges, embedded interpreters, remote processing services, wholesale vendoring, or mechanical source translation presented as independent work. Existing optional platform shells and the existing Stage 5 contract are outside this prohibition's migration scope and should not be rewritten.

Retain established low-level Rust primitives such as RustFFT, Hound, serde, and existing craft utilities. A new general-purpose dependency requires a concrete gap, pinned version, feature footprint, provenance, and comparison with the existing implementation. The default plan adds no external DSP framework.

### SC-LIB-002 — Preserve the governing audio contract

Preserve single-source operation, stage order, dry-first review, revision-bound approval, dry-only surgical editing, independent bypass, uncertainty, and explicit state. One source may contain chords, repeated excitation, simultaneous partials, and overlapping ringing.

A successful monophonic voice implementation must not silently narrow the application's broader single-source contract. Unsupported musical structures require an honest unsupported or uncertain result.

### SC-LIB-003 — One production processing route

Desktop jobs, `AudioPipelineEngine`, CLI operations, qualification, and supported platform adapters must use the same source-aware analysis and synthesis implementation. Add a small internal service or function only if existing `reperform` entry points cannot carry the required request context cleanly.

Capability selection must describe the actual algorithm and tested signal conditions. Qualification must record the same effective configuration and implementation identity that production uses. Avoid a dynamic plugin registry, multiple parallel engine facades, or per-UI copies of the algorithm.

Qualification executes the production implementation as the system under test. Preserve independent annotations, independent musical scoring, and held-out cases. Expected pitch, voicing, onset, and quality labels must not come from the same analyzer outputs being evaluated. Common-path consistency establishes integration consistency; independent metrics and listening establish reconstruction quality.

### SC-LIB-004 — Source-free synthesis

Analysis may read original samples to measure evidence. Synthesis receives only approved evidence-derived parameters, rendering instructions, and explicit configuration.

Exclude original PCM, original phase, sampled attacks, copied residual audio, encoded source fragments, complex spectra carrying original phase, and source-file access capabilities from synthesis-facing data. Dense arrays require a documented physical or statistical meaning; a renamed waveform is still excluded.

Generate oscillator phase and noise from documented initialization, continuity, and seed policies. Persist generated phase state only when required for deterministic continuation; never substitute measured source phase. Verify the packet schema and render in a separate process with no access to the original source. The separate process is a verification fixture, not an application processing backend.

### SC-LIB-005 — Evidence remains immutable

Keep measured `ReferenceShape` semantics separate from editable rendering instructions. Explicit reanalysis creates a new evidence revision. Voicing, microphone, room, and downstream setting changes preserve the evidence identity and hash.

The existing `Performance` representation may need a versioned extension for trajectories, spectral envelopes, and noise parameters. Preserve valid older sessions through explicit migrations. Avoid discarding richer evidence merely to fit a single pitch or note preset. Preserve hypotheses and uncertain spans.

### SC-LIB-006 — Honest capability and uncertainty

Retain Supported, Uncertain, OutOfTarget, and Silence as distinct classifications. Retain evidence strength separately. Quiet coherent content must not automatically become silence or generic noise.

Source-family metadata and expected ranges guide configuration, not replacement evidence. Male/female labels must not enforce fixed pitch bands; test the actual registers and vocal behaviors. A voice ensemble requires separate scope and must not inherit solo-voice qualification.

### SC-LIB-007 — Explicit audio units and timing

Every processing boundary declares rate, channels/layout, sample representation, frame count, and logical timeline origin. Distinguish frames from interleaved sample elements. Reject invalid rates, inconsistent lengths, non-finite input, and unsupported layouts through defined errors.

Preserve original bytes. Decoding, channel conversion, and resampling create identified derivatives with checksums and provenance. Never silently downmix, pad, truncate, resample, or relabel a derivative as original.

Use integer frame bounds for committed regions and excerpts. A full dry render covers the full declared reference frame count; a preview excerpt remains explicitly labeled with a logical origin. Separate algorithmic latency and window padding from musical timing, physical delay, and intentional effect tails.

### SC-LIB-008 — Guarded publication and immutable revisions

Use the existing `AppSession`, `AudioArtifact`, and `CompletionGuard` machinery. Every mutating job carries session/source identity, ordering, input evidence or parent revision, and effective configuration. Cancellation, source replacement, Undo, and superseding requests must prevent stale publication.

Published audio buffers remain immutable. New audio receives a new revision, content hash, provenance, and producing configuration. Cache keys include the relevant implementation identity and parameters. An analysis implementation change affects analysis provenance; a synthesis-only change must not rewrite measured evidence.

### SC-LIB-009 — GPUI remains presentation

GPUI requests work, presents cached results, exposes supported controls, and shows truthful status. GPUI rendering, hover, zoom, freeze, selection display, or meter refresh must not alter audio, evidence, effective DSP settings, or render fingerprints. Display interactions must not seek, restart, pause, change playback rate, or otherwise modify transport state. During paused playback, the playhead remains unchanged. During active playback, the playhead follows the audio clock without a display-induced discontinuity.

Run decoding, hashing, analysis, offline synthesis, report calculation, and expensive visualization preparation through bounded background work. GPU interface rendering does not establish GPU audio computation.

### SC-LIB-010 — Editing and bypass retain exact contracts

Keep localized processing on generated dry audio before capture. Samples outside an accepted Stage 2 edit remain bit-identical. Confine transition ramps to the authorized region and preserve the documented frequency-mask behavior without claiming perfect spectral isolation.

Each bypass preserves settings and follows the existing identity contract. No bypass or fallback may insert original audio. A future built-in correction must have an explicit user action and revision; a measurement display cannot perform a hidden edit.

### SC-LIB-011 — Measurements are observations

Expose rate-aware, channel-aware, revision-bound measurement results through existing metrics/report structures. Start with sample peak, RMS/envelope, spectral distribution, and validated loudness/true-peak measurements where the existing Rust implementation supports the required configuration.

Represent insufficient duration, silence, unsupported layouts, and undefined results explicitly. JSON must not contain NaN or infinity. Raw measurements remain distinct from optional audition gain or display reference curves. Pink-noise balance, a calibration level, or a loudness target must not become a universal reconstruction-quality test.

### SC-LIB-012 — Bounded offline execution first

The initial integration performs analysis and reconstruction on workers and plays completed buffers. Reuse plans and scratch memory where measured cost warrants reuse. Bound queued jobs, cache growth, parameter size, and processing allocation with limits derived from the supported input contract.

Place cancellation checks inside long analysis/render loops, not solely before and after the whole operation. Record cancellation latency and memory behavior on declared targets. Keep application state locks short; avoid holding a session mutex through DSP or filesystem operations.

A future live processor requires separate proof of bounded callback work, prepared state, no allocation/locking/I/O in the callback, latency/tail behavior, and shutdown safety. An upstream real-time claim or a block-processing method does not provide that proof.

### SC-LIB-013 — Persistence and recovery

Save evidence schema/version, analysis provenance, rendering implementation/version, effective configuration, seed policy, frame metadata, parent revision, and artifact identity. Use existing atomic persistence utilities and validate loaded data before publication.

Reload must reproduce the declared state or report a precise incompatibility. Disabling a candidate implementation preserves saved evidence, prior rendered artifacts, and project readability. Never silently substitute a different algorithm for a saved implementation/version.

### SC-LIB-014 — Qualification is evidence-based

Preserve the versioned recorded-source protocol and criteria. Separate synthetic engineering controls, development recordings, held-out recordings, and human listening. Missing recordings remain BLOCKED; unperformed listening remains NOT RUN; an unimplemented claimed capability remains FAIL under the existing criteria.

Define any necessary new measures and acceptance targets before evaluating held-out material. Do not weaken criteria, alter annotations to match output, drop difficult cases, or optimize solely for a louder result. Fresh phase and noise require perceptual and structural comparison; source waveform equality cannot serve as the sole fidelity measure.

### SC-LIB-015 — Traceable methods and dependencies

Record the selected equations/methods, original references, SpectraCraft deviations, numerical assumptions, implementation files, and test evidence. External code and data licenses remain relevant when external material is actually reused; a Rust translation does not remove provenance obligations.

Use independent implementations of published methods for new DSP. No ZERO PINK source, binary extraction, artwork, or proprietary implementation enters the codebase. WORLD/Essentia native integration and Python SMS runtimes are excluded from this plan. Sources: [E1–E8](SOURCES.md).

### SC-LIB-016 — Reachable working delivery

A completed reconstruction increment must import a supported recording, extract actual evidence, serialize approved parameters, synthesize fresh samples from those parameters, publish an immutable revision, and support the existing comparison/playback/export workflow. The same result must be testable through the core and qualification path.

Unused modules, generic interfaces without implementations, placeholder values, fallback tones, mock measurements, copied-source output, or standalone demo projects do not satisfy completion. Candidate visibility may precede qualification only under the existing Candidate policy and with truthful limitations.

### SC-LIB-017 — Durable recall with truthful status

Keep repository documents as explicit restart context. Read current source and reconcile recorded state before resuming. Update `RECALL.md` and `STATUS.json` after meaningful changes, retaining evidence and identifying superseded results.

Distinguish source inspection, implementation, executed checks, real-recording qualification, and human approval. Automatic Google AI Studio discovery or permanent conversational memory must not be promised.

### SC-LIB-018 — Numerical and synthesis correctness

Document FFT scaling, window definition, hop size, boundary handling, frequency units, interpolation, and overlap-add normalization wherever relevant. Test DC, silence, near-Nyquist content, very short buffers, boundary attacks, and partial tails. Keep synthesis phases continuous through pitch movement and preserve repeated attacks and overlapping ringing.

Band-limit generated components according to the actual output rate. Generate stochastic components from modeled statistics with per-render deterministic state. Repeated rendering under the same declared build/configuration must follow existing deterministic gates; cross-platform bit equality requires separate evidence and must not be assumed.

## 4. Delivery boundaries

The core remains UI-free and device-free under the existing default and `plugin-ffi` feature boundaries. GPUI remains the desktop surface. Existing mobile and browser adapters call the same Rust implementation when those paths are supported; this project does not add a browser DSP substitute.

Keep changes near `reperform`, shared metrics, session/jobs, pipeline, qualification, and the smallest GPUI connection. Avoid moving every DSP module, renaming the workspace, redesigning the UI, replacing `craft-libs`, or adding a general graph engine.

The implementation plan supplies phase gates and rollback rules. The verification matrix supplies required evidence. Neither document authorizes fabricated test results or unsupported source-family claims.
