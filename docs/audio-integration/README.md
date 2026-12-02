# Native Rust audio integration: document index

Prepared December 1, 2026. Inspected baseline: `3dfce5efa2c120778cc8d91ac6e68bbc1a86db1e` on `trip3980/spectracraft` main.

## Objective

Build useful audio engineering capabilities directly into SpectraCraft's Rust engine. Preserve the existing application, audio contract, session model, and GPUI boundary. Use established methods as research references while keeping the new processing implementation owned, readable, and testable inside SpectraCraft.

The current handoff is a proposal and implementation instruction package. No new DSP feature, product test, or recording qualification has been completed by creating these documents.

## Reading order

| Document | Responsibility |
| --- | --- |
| Existing root specification, Bible, project instructions, platform guide, and audit ledger | Governing architecture and current project obligations |
| [RECALL.md](RECALL.md) | Compact restart context and next action |
| [STATUS.json](STATUS.json) | Machine-readable progress, decisions, and evidence references |
| [INTEGRATION_SPEC.md](INTEGRATION_SPEC.md) | Required behavior and architecture boundaries |
| [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) | Six ordered phases with files, acceptance, and rollback |
| [DEPENDENCY_DECISIONS.md](DEPENDENCY_DECISIONS.md) | Existing primitives, research references, and excluded integration routes |
| [VERIFICATION_MATRIX.md](VERIFICATION_MATRIX.md) | Concrete checks and evidence requirements |
| [SOURCES.md](SOURCES.md) | Commit-pinned repository evidence and primary research references |
| [Google AI Studio prompt](../../GOOGLE_AI_STUDIO_PROMPT.md) | Complete initial implementation instruction |
| [Apply instructions](../../APPLY_INSTRUCTIONS.md) | Import, merge, and resume workflow |

## Meaning of unified Rust integration

SpectraCraft owns the algorithm implementations, domain types, processing decisions, persistence, and user-visible behavior. Existing Rust numerical primitives remain useful foundations. Another application's executable, plugin interface, UI, session system, or runtime must not become SpectraCraft's hidden processing engine.

A capability counts as integrated when the actual application calls the implementation, qualifications exercise the same code, saved sessions preserve the result's identity, and failure paths produce honest errors. A standalone demonstration or an interface around an unimplemented algorithm does not meet that standard.

## Document authority and maintenance

The canonical `SPECTRACRAFT_SPEC.md` and current project rules remain authoritative. These documents add proposed `SC-LIB-*` requirements without replacing existing `SC-*` requirements. The user has explicitly selected native Rust implementation for this work.

Update `RECALL.md` and `STATUS.json` together after meaningful progress. Record source inspection separately from executed checks. Keep historical evidence, identify superseded outcomes, and revalidate affected behavior after relevant code, configuration, dependency, or fixture changes.

## First task

Start P0: inspect current HEAD, preserve local modifications, import these documents safely, run the available baseline gates, and record concrete blockers. Then complete the shared production/qualification route before adding a new source-family claim.
