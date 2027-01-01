// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Manifest-driven recorded-source qualification runner and independent Rust scorer.
//!
//! Split cleanly into focused submodules:
//! - [`types`]: manifest schema, frozen criteria, scorer identity, and report structures
//! - [`controls`]: built-in deterministic synthetic engineering controls
//! - [`scorer`]: independent Rust YIN, multi-pitch salience, pitch-coverage, contour,
//!   resonance-vs-excitation, and unpitched transient scorers
//! - [`campaign`]: backend-decoupled qualification campaign runner, historical artifact
//!   attribution, evidence packager, and 138-source coverage matrix generator

pub mod campaign;
pub mod capability;
pub(crate) mod controls;
pub mod scorer;
pub mod types;

pub use campaign::{
    build_coverage_matrix, build_scorer_identity, build_scorer_identity_with_placement,
    evaluate_verified_historical_artifact_dirs, generate_coverage_matrix_file,
    package_qualification_evidence_with_backend,
    package_qualification_evidence_with_backend_and_placement,
    run_identical_scorer_baseline_attribution_with_backend,
    run_qualification_campaign_with_backend, run_qualification_campaign_with_backend_and_options,
    run_qualification_campaign_with_backend_and_scorer,
    score_rendered_audio_under_identical_scorers, CaseRenderOutcome, QualificationBackend,
    RoutingComparisonOutcome,
};
pub use capability::{describe_source_capability, source_analysis_capability};
pub use scorer::{
    evaluate_pitch_coverage, evaluate_pitch_coverage_from_frames,
    evaluate_reference_vs_dry_contour, evaluate_resonance_vs_false_excitation,
};
pub use types::{
    CaseMismatchTable, CaseQualificationResult, ContinuousVoicedPitchCriteria,
    ContourEvaluationReport, ExpectedEvent, FalseVoicingCriteria, FixtureCase,
    MultiPitchEvaluationReport, MusicalTargetCriteria, NoteMismatchEntry, PitchCoverageReport,
    PitchedNoteCriteria, QualificationCriteria, QualificationManifest, QualificationRunReport,
    ResonanceExcitationReport, ScorerIdentity, ScorerVersion, StatusRulesCriteria,
    TechnicalGateCriteria, UnmatchedDetectedEntry, UnpitchedHitCriteria,
};
