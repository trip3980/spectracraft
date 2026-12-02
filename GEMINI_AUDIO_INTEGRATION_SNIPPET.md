## Native Rust audio integration

For built-in analysis, measurement, reconstruction, or DSP work, explicitly read the current project instructions, `SPECTRACRAFT_SPEC.md`, `SPECTRACRAFT_BIBLE.md`, `PLATFORM.md`, and relevant `AUDIT_PROGRESS.md` entries. Then read `docs/audio-integration/README.md`, `RECALL.md`, `STATUS.json`, `INTEGRATION_SPEC.md`, the relevant `IMPLEMENTATION_PLAN.md` phase, `DEPENDENCY_DECISIONS.md`, and `VERIFICATION_MATRIX.md`.

Implement the new algorithms as SpectraCraft-owned Rust modules inside the existing engine. External projects supply research references; this work must not introduce shell projects, foreign audio applications, plugin hosting, Python/C++ bridges, embedded runtimes, subprocess backends, or wholesale vendoring. Preserve established low-level Rust dependencies unless a specific verified need requires a change. Keep the existing optional Stage 5 architecture unchanged unless the active phase specifically requires a narrow correction.

Confirm the actual branch, HEAD, and local modifications before trusting recorded status. Preserve single-source operation, immutable evidence and revisions, fresh synthesis, dry-first review, dry-only surgical editing, independent bypass, and revision-bound human approval. Exclude original PCM, source phase, sampled attacks, copied residual audio, and encoded waveform fragments from synthesis-facing data and generated outputs.

Route desktop, engine, CLI, and qualification through the same Rust processing functions. Keep expensive work outside GPUI rendering and audio callbacks. Require a functioning application path with focused tests; empty modules, unconnected abstractions, synthetic substitutes for missing recordings, and compilation alone do not establish completion.

After meaningful changes, update the integration status and recall records with exact source identity, actual evidence, limitations, and the next concrete action. Preserve existing audit history and unrelated changes. Repository records provide explicit context for future sessions; automatic discovery or permanent conversational memory must not be assumed.
