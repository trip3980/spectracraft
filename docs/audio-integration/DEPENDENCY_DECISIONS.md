# Method and dependency decisions

Prepared December 1, 2026. These decisions guide the implementation; no new dependency has been installed by this handoff.

## D01 — The application owns the new Rust algorithms

**Decision: REQUIRED by the user.** Implement new domain processing directly in SpectraCraft's existing Rust core. Research established methods, define the needed behavior, and write cohesive Rust code using SpectraCraft's data and lifecycle contracts.

Do not integrate another audio application behind a wrapper, retain a separate borrowed session engine, create a shell project, or invoke an external DSP executable. C++/Python bridges, embedded runtimes, and whole-project ports are excluded from this plan. An existing platform adapter is not a reason to move audio processing outside Rust.

Existing general-purpose Rust dependencies remain legitimate foundations. SpectraCraft owns the newly developed algorithms and integration; upstream dependencies retain upstream authorship and license obligations. Removing validated numerical primitives solely to claim zero dependencies would create unrelated maintenance work.

## D02 — Keep the current workspace foundations

**Decision: RETAIN, subject to current-source verification.** Preserve `spectracraft-mono`, the pinned `craft-libs` utilities, the root lockfile, and the existing GPUI/core separation. Reuse existing ownership, atomic-save, settings, report, worker, and session facilities.

The inspected core manifest already uses RustFFT and Hound through workspace pins and includes optional Rust `ebur128 = 0.1.10` under `bench`. The handoff does not request dependency upgrades. Sources: [R5, R6](SOURCES.md).

## D03 — Candidate/reference disposition

| Project or technique | Role under this handoff | Allowed implementation action |
| --- | --- | --- |
| Existing RustFFT | Retained numerical primitive | Reuse planning, scratch buffers, and transforms; implement SpectraCraft's own windowing, evidence extraction, normalization, and rendering logic |
| Existing Rust `ebur128` | Retained measurement primitive | Expose validated existing capabilities through owned result types and narrow feature wiring; do not add a native C bridge |
| Existing Hound | Retained WAV boundary | Preserve format validation and original/derivative identity; do not broaden input claims without implementation |
| WORLD papers and repository | REFERENCE_ONLY | Study voice representation and validation; independently implement the selected method in Rust; no C++ library, FFI, or subprocess |
| Spectral-modeling publications / Essentia documentation | REFERENCE_ONLY | Study partial trajectories and statistical noise envelopes; implement the chosen representation in owned Rust; no Essentia dependency or source-preserving residual path |
| FunDSP | REFERENCE_ONLY | Compare component design and documented DSP behavior; do not add the framework or expression interpreter as the core engine |
| ZERO PINK | PRODUCT_REFERENCE_ONLY | Identify useful measurement/workflow concepts; implement independently from documented public methods; do not copy code, binaries, artwork, or branded UI |
| New decoder/resampler/concurrency crates | DEFERRED | Consider a small Rust primitive only when a demonstrated gap cannot reasonably use the existing implementation; record scope and evidence before adding |
| Python SMS libraries, JUCE applications, native plugin wrappers | EXCLUDED_FROM_THIS_PLAN | No runtime, build-time DSP generation, qualification dependency, or foreign processing backend |

RustFFT's documentation describes pure-Rust FFT processing and explicit output normalization. The Rust `ebur128` project documents loudness and true-peak analysis. Those primitives do not independently establish SpectraCraft's end-to-end measurement correctness. Sources: [E1, E2](SOURCES.md).

## D04 — Use published methods without disguising source reuse

**Decision: independently implemented Rust is the default.** Record equations, input assumptions, units, reference publication, algorithmic deviations, and focused test evidence. Do not translate another project's implementation line by line and remove attribution.

The public WORLD reference concerns speech analysis/synthesis. SpectraCraft's broader instrument catalog therefore needs separate evidence. The sinusoidal-plus-stochastic literature provides a useful representation of partial trajectories and modeled noise, while SpectraCraft still needs independent numerical and listening validation. Sources: [E3, E4](SOURCES.md).

Essentia's SPS API accepts phase values. SpectraCraft must generate phase under the canonical policy instead of forwarding original phase, and must validate the resulting independent implementation. Statistical noise envelopes are permitted evidence; copied residual audio remains excluded. Source: [E5](SOURCES.md).

ZERO PINK's terms describe software-use rights and reserved ownership, rather than a source-embedding license. Essentia publishes open/commercial licensing information and distinguishes third-party dependencies and models. This handoff avoids adopting those codebases; any later proposal involving actual code reuse requires a separate documented license/provenance assessment. Sources: [E6, E7](SOURCES.md).

## D05 — Select useful native capabilities before expanding feature count

| Native capability | Existing home to inspect first | Required application result |
| --- | --- | --- |
| Peak/RMS/envelope/spectral measurements | `metrics.rs`, `technical_report.rs`, `visualization.rs` | Revision-bound report and GPUI results with defined units and validity |
| Loudness and true peak | `bench.rs`, core manifest, shared metrics | Tested measurement exposure without unrelated bench dependencies |
| Common analysis selection | `reperform.rs`, `app_jobs.rs`, `pipeline.rs`, `source_qualification.rs` | Identical production and qualification route |
| Pitch, partial, amplitude, and supported noise evidence | `reperform.rs`, `harmonic.rs`, existing DSP modules | Serializable owned evidence with uncertainty and provenance |
| Fresh oscillator/noise reconstruction | `reperform.rs`, existing synthesis helpers | Generated samples from saved parameters with no original audio access |
| Later explicit local correction | `region_edit.rs` and the relevant existing stage | A separate accepted edit on generated dry audio with exact region/bypass/revision behavior |

Pink-noise balance, a VU calibration, or a fixed loudness target may be useful display references. Such references must not become universal correctness criteria for isolated voices, strings, or woodwinds. The measurement and reconstruction contracts determine the actual acceptance criteria.

## D06 — First reconstruction increment

**Decision: solo-voice increment after shared routing and measurements.** The initial voice scope must be declared from available evidence and implemented algorithms. Include low/high register and voiced/unvoiced transitions in the evaluation design; do not equate male/female catalog names with fixed frequency bounds.

The implementation should derive time-varying parameters and synthesize new audio in Rust. A generic preset that merely resembles a voice does not demonstrate reconstruction of the recorded performance. Guitar remains a regression case; strings, woodwinds, brass, keyboards, percussion, and ensembles retain separate capability and qualification records.

## Decision-record template for implementation

Add one small record per substantive algorithm or dependency decision:

- Decision ID and date; actual source commit and local-change identity.
- Concrete processing gap and selected delivery scope.
- Existing implementation examined and reason for a change.
- Method/publication URLs and any actual code/data provenance.
- Owned Rust files/functions and production callers.
- Representation, units, assumptions, unsupported conditions, and uncertainty policy.
- Dependencies/features/pins, or explicit confirmation of no dependency change.
- Frozen acceptance measures, development recordings, and held-out recordings.
- Focused test/evidence references and known limitations.
- Persistence/version impact and rollback consequences.

A reference entry is not an adoption decision. A successful compilation is not a quality decision. A proposed method remains proposed until reachable Rust implementation and appropriate evidence exist.

## D07 — First Owned Rust Solo-Voice Reconstruction Increment (`voice_model.rs`)

- **Decision ID & date:** D07 (2026-12-01); applied on the post-`3dfce5e` working tree (`F01`–`F20` repair baseline).
- **Concrete processing gap & delivery scope:** Prior to D07, solo voice catalog entries (`VoiceMale`, `VoiceFemale`) were routed to `reperform::analyze_guitar` (75–1400 Hz guitar string model) and `VoiceEnsemble` was also routed to `analyze_guitar`. D07 introduces SpectraCraft's first owned solo-voice analysis and fresh synthesis module covering one solo voice across a gender-agnostic `60–1100 Hz` fundamental range with explicit `Voiced`, `Unvoiced`, `Uncertain`, and `Silence` states. Vocal ensembles/choirs (`VoiceEnsemble`) are reclassified as `SourceAnalysisCapability::Unsupported` until a separate multi-voice/ensemble increment exists.
- **Existing implementation examined:** `reperform.rs` (`analyze_guitar`, `analyze_yin_pitched_band`, `synthesize_dry_for_source_with_voicing`), `harmonic.rs`, and `lib.rs` (overlap-add texture noise). Guitar string-state synthesis lacks continuous formant-envelope tracking and voiced/unvoiced aperiodicity shaping required for human voice.
- **Method / primary literature references (independently implemented in Rust; zero foreign code copied):**
  - Harmonic-plus-stochastic decomposition: X. Serra & J. O. Smith III, "Spectral Modeling Synthesis: A Sound Analysis/Synthesis System Based on a Deterministic Plus Stochastic Decomposition," *Computer Music Journal*, 14(4):12–24, 1990.
  - Pitch estimation (YIN CMNDF): A. de Cheveigné & H. Kawahara, "YIN, a fundamental frequency estimator for speech and music," *J. Acoust. Soc. Am.*, 111(4):1917–1930, 2002.
  - Source-filter vocal parameterization (research context only; no WORLD C++ code/bindings used): M. Morise, F. Yokomori, & K. Ozawa, "WORLD: A Vocoder-Based High-Quality Speech Synthesis System for Real-Time Applications," *IEICE Trans. Inf. & Syst.*, E99-D(7):1877–1884, 2016.
- **Owned Rust files & production callers:**
  - `spectracraft-mono/src/voice_model.rs` (`VoiceTrack`, `VoiceFrame`, `VoiceFrameState`, `analyze_solo_voice`, `analyze_solo_voice_performance`, `synthesize_solo_voice`, `synthesize_solo_voice_with_seed`, `VoiceTrack::validate_source_free`).
  - Wired into `reperform::SourceAnalysisCapability::SoloVoice`, `reperform::analyze_for_source`, `Performance::synthesize_dry_for_source_with_voicing`, `app_jobs::execute_job`, `pipeline::AudioPipelineEngine`, and `source_qualification::run_qualification_campaign`.
- **Representation, units, assumptions, unsupported conditions & uncertainty policy:**
  - `VoiceTrack` (`version = 1`, `sample_rate` in Hz, `original_frames` in samples, `hop_samples` = 10 ms, deterministic `seed: u64`, `frames: Vec<VoiceFrame>`).
  - Each `VoiceFrame` stores strictly source-free parameters: `time_s` (seconds), `state` (`Voiced | Unvoiced | Uncertain | Silence`), `f0_hz: Option<f32>` (`60.0..=1100.0` Hz, gender-agnostic), `voicing_confidence` (`0..1`), `rms` (linear amplitude), `spectral_envelope_db: [f32; 24]` (24 Bark/ERB smoothed magnitude bands in relative dB, `[-80, 0]`), and `aperiodicity: [f32; 4]` (4 broad bands `0–1`, `1–3`, `3–6`, `6+` kHz).
  - Strictly excludes original PCM, source phase, sampled attacks, copied residual audio, and raw waveform fragments (`SC-LIB-004`).
  - Synthesis generates fresh continuous phase-accumulating band-limited harmonics (`< 0.45 * sample_rate`) plus deterministically seeded overlap-add shaped noise via existing `rustfft`.
  - Assumptions & limitations: single solo voice only; no polyphonic vocal harmony/choir support; plosive burst micro-transients and fine formant transitions beyond 10 ms / 24-band resolution remain explicit limitations; `Uncertain` frames are preserved rather than forced into confident pitch claims.
- **Dependencies / features / pins:** ZERO new crates added; reuses existing workspace `rustfft` and `serde`.
- **Frozen acceptance measures & evaluation scope:**
  - Automated technical gates (`V01`–`V07`, `V12`, `V15`): source-free round-trip serialization, zero original PCM/phase reuse, exact frame length preservation, deterministic repeat render, distinct seed stochastic variation, gender-agnostic pitch tracking (95 Hz & 520 Hz tested on both male and female catalog entries), sustained vowels, vibrato/glide continuity, unvoiced fricative bursts, silence preservation, and `spectracraft-qa qualify-sources` (`ctrl_vocal_sustained_vowel`).
  - Real licensed solo-voice recordings (development + held-out) and human listening review (`V14`, `V18`) remain `NOT_RUN` / `BLOCKED` until real recordings with provenance are supplied in the test environment.
- **Persistence / version impact & rollback:** Added optional `#[serde(default, skip_serializing_if = "Option::is_none")] voice_track: Option<VoiceTrack>` on `Performance` (100% backward-compatible with existing `Performance` JSON). `VoiceTrack.version != 1` is rejected explicitly rather than silently downgraded. Rollback cleanly reverts `SourceAnalysisCapability::SoloVoice` routing and removes `voice_model.rs` without breaking prior artifacts.

