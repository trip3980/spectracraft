# Sources and inspected baseline

Inspection date: December 1, 2026. Repository: [trip3980/vectracraft-vx](https://github.com/trip3980/vectracraft-vx).

The main-branch head inspected during document preparation was [3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e](https://github.com/trip3980/vectracraft-vx/commit/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e), committed November 30, 2026. The source observations below do not establish product-test execution, audio quality, or release readiness.

## Repository evidence

| ID | Source | Relevance |
| --- | --- | --- |
| R1 | [VECTRACRAFT_SPEC.md](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/VECTRACRAFT_SPEC.md) | Canonical stages, fresh-signal rules, evidence ownership, timing, immutable generated audio |
| R2 | [VECTRACRAFT_BIBLE.md](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/VECTRACRAFT_BIBLE.md) | Rust processing policy, stable requirements, Candidate policy, enforcement obligations |
| R3 | [GEMINI.md](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/GEMINI.md) | Existing project guidance and evidence discipline |
| R4 | [PLATFORM.md](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/PLATFORM.md) | Declared GPUI desktop, mobile packaging, secondary browser, and UI-free core boundaries |
| R5 | [Root Cargo.toml](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/Cargo.toml) | Workspace members, toolchain declarations, shared dependency pins |
| R6 | [Core Cargo.toml](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/Cargo.toml) | Existing Rust numerical/file dependencies and optional bench/playback/dialog features |
| R7 | [reperform.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/reperform.rs) | Owned performance data, evidence states, current source dispatch and synthesis |
| R8 | [app_jobs.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/app_jobs.rs) | `DryRegen` analysis call, worker results, cancellation |
| R9 | [pipeline.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/pipeline.rs) | Engine analysis call, synthesis reuse, generated-dry editing, stage facade |
| R10 | [source_qualification.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/source_qualification.rs) | Current source-aware analysis route, serialized-cue rendering, qualification gates |
| R11 | [app_session.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/app_session.rs) | Session, artifact, revision, and completion-guard integration area |
| R12 | [metrics.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/metrics.rs), [bench.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/bench.rs), [technical_report.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/technical_report.rs) | Existing measurements and report structures to reuse |
| R13 | [visualization.rs](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/src/visualization.rs), [GPUI source directory](https://github.com/trip3980/vectracraft-vx/tree/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/apps/vectracraft-gpui/src) | CPU visualization preparation and existing desktop connection points |
| R14 | [Qualification criteria](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/source-qualification/criteria.json), [protocol](https://github.com/trip3980/vectracraft-vx/blob/3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e/vectracraft-mono/source-qualification/PROTOCOL.md) | Existing versioned gates, musical targets, and honest status requirements |

### Specific observed patterns

- `app_jobs.rs`, around the `JobRequest::DryRegen` branch: the worker calls `reperform::analyze_guitar` before source-specific dry rendering.
- `pipeline.rs`, around `regenerate_dry_from_reference`: the engine calls `reperform::analyze_guitar`; `resynthesize_dry_from_cues` already exposes cue reuse.
- `source_qualification.rs`, around the shared analysis block: qualification calls `reperform::analyze_for_source` and renders deserialized `Performance` data.
- `reperform.rs`, near `SourceAnalysisCapability` and `source_analysis_capability`: three implemented capability classes plus Unsupported are declared, while several catalog families share the guitar-pitched mapping.
- `criteria.json`: the inspected criteria version is `1.0.0`; missing recordings are BLOCKED, unperformed listening is NOT RUN, and unimplemented claimed capabilities are FAIL.

These observations explain the first integration priorities. These observations are not a fresh exhaustive audit and must be rechecked against the receiving branch.

## Primary method and project references

| ID | Primary source | Permitted use in this plan |
| --- | --- | --- |
| E1 | [RustFFT 6.4.1 documentation](https://docs.rs/rustfft/6.4.1/rustfft/) | Existing Rust transform usage, planning, normalization, and numerical assumptions |
| E2 | [Rust ebur128 project](https://github.com/sdroege/ebur128) | Existing Rust loudness/true-peak primitive and upstream measurement documentation |
| E3 | [Morise, Yokomori, and Ozawa, WORLD, 2016](https://www.jstage.jst.go.jp/article/transinf/E99.D/7/E99.D_2015EDP7457/_article), [WORLD research repository](https://github.com/mmorise/World) | Voice-method research and bibliography; no native library integration |
| E4 | [Serra and Smith, Spectral Modeling Synthesis, 1990](https://mtg.upf.edu/node/251), [UPF SMS research overview](https://www.upf.edu/web/mtg/sms-tools) | Partial-trajectory and stochastic-model concepts for an independently implemented Rust design |
| E5 | [Essentia SpsModelSynth API](https://essentia.upf.edu/reference/std_SpsModelSynth.html) | Reference representation and phase-input distinction; no Essentia runtime |
| E6 | [Essentia licensing information](https://essentia.upf.edu/licensing_information.html) | Provenance context for excluded code adoption and separately licensed dependencies/models |
| E7 | [ZERO PINK terms](https://zeropink.net/legal/terms/), [ZERO PINK product site](https://zeropink.net/) | Product/workflow reference; no source embedding or binary extraction |
| E8 | [FunDSP project](https://github.com/SamiPerttu/fundsp) | Rust DSP component-design reference; no automatic framework adoption |
| E9 | [EBU loudness specifications and test material](https://tech.ebu.ch/loudness), [EBU Tech 3341](https://tech.ebu.ch/publications/tech3341) | Primary measurement definitions and applicable validation material |

The implementation must cite the exact method actually used and document deviations. A paper's results do not establish performance of a new VectraCraft implementation. A project's public source availability does not remove license obligations, and a product page does not establish independent technical validation.

## Evidence limits of this package

This document task inspected repository source and public primary references. This document task did not modify VectraCraft processing code, run the new product test matrix, acquire recording corpora, conduct listening review, or demonstrate new source-family support. The package validation concerns document integrity only.
