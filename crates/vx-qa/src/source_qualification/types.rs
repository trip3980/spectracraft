// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Data types, manifest schema, frozen criteria, scorer identity, and report structures
//! for manifest-driven recorded-source qualification.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct QualificationManifest {
    pub schema_version: String,
    pub manifest_version: String,
    pub baseline_commit: String,
    pub cases: Vec<FixtureCase>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FixtureCase {
    pub case_id: String,
    pub source_catalog_id: String,
    pub display_family: String,
    pub provenance_class: String,
    pub partition: String,
    pub performance_group: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub dataset: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub asset_identifier: Option<String>,
    #[serde(default)]
    pub attribution: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub performer_identity: Option<String>,
    #[serde(default)]
    pub release_identifier: Option<String>,
    #[serde(default)]
    pub publisher_checksum: Option<String>,
    #[serde(default)]
    pub conversion_lineage: Option<String>,
    #[serde(default)]
    pub annotation_reference: Option<String>,
    #[serde(default)]
    pub annotation_sha256: Option<String>,
    #[serde(default)]
    pub upstream_original_sha256: Option<String>,
    #[serde(default)]
    pub local_wav_env_var: Option<String>,
    #[serde(default)]
    pub local_wav_path: Option<String>,
    #[serde(default)]
    pub expected_wav_sha256: Option<String>,
    #[serde(default)]
    pub expected_sample_rate: Option<u32>,
    #[serde(default)]
    pub expected_channels: Option<u16>,
    #[serde(default)]
    pub expected_frame_count: Option<usize>,
    #[serde(default)]
    pub recording_specific_diagnostic_windows_s: Vec<[f64; 2]>,
    #[serde(default)]
    pub required_application_surfaces: Vec<String>,
    #[serde(default)]
    pub expected_events: Vec<ExpectedEvent>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ExpectedEvent {
    pub kind: String,
    pub onset_s: f64,
    pub offset_s: f64,
    #[serde(default)]
    pub hz: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QualificationCriteria {
    pub schema_version: String,
    pub criteria_version: String,
    pub frozen_date: String,
    pub baseline_commit: String,
    pub policy: String,
    pub technical_gates: TechnicalGateCriteria,
    pub musical_targets: MusicalTargetCriteria,
    pub status_rules: StatusRulesCriteria,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TechnicalGateCriteria {
    pub require_original_sha256_unchanged: bool,
    pub require_source_free_cue_roundtrip: bool,
    pub require_deterministic_repeat_render: bool,
    pub require_all_samples_finite: bool,
    pub max_abs_sample_headroom: f64,
    pub require_exact_frame_count_preservation: bool,
    pub min_non_silent_rms: f64,
    pub require_stage2_to_5_identity_bypass: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicalTargetCriteria {
    pub pitched_notes: PitchedNoteCriteria,
    pub continuous_voiced_pitch: ContinuousVoicedPitchCriteria,
    pub unpitched_hits: UnpitchedHitCriteria,
    pub false_voicing: FalseVoicingCriteria,
    pub prohibited_scorer_transforms: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PitchedNoteCriteria {
    pub min_precision: f64,
    pub min_recall: f64,
    pub onset_tolerance_ms: f64,
    pub pitch_tolerance_cents: f64,
    pub offset_tolerance_min_ms: f64,
    pub offset_tolerance_duration_fraction: f64,
    pub allow_octave_folding: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContinuousVoicedPitchCriteria {
    pub min_frame_accuracy_within_cents: f64,
    pub pitch_tolerance_cents: f64,
    pub max_raw_octave_error_rate: f64,
    pub count_unresolved_as_incorrect: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnpitchedHitCriteria {
    pub min_precision: f64,
    pub min_recall: f64,
    pub onset_tolerance_ms: f64,
    pub include_ghost_notes_in_denominator: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FalseVoicingCriteria {
    pub max_false_voicing_unvoiced_rate: f64,
    pub max_false_voicing_silent_rate: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusRulesCriteria {
    pub missing_local_recording: String,
    pub unimplemented_claimed_capability: String,
    pub inapplicable_metric_with_predeclared_reason: String,
    pub unperformed_human_listening: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScorerVersion {
    /// Exact `checkpoint5` monophonic YIN scorer (`60 ms` window, `32-2000 Hz`, no pre-onset half-window guard).
    V1_0Checkpoint5Mono,
    /// Exact `checkpoint6` capability-bounded monophonic YIN scorer (`60/85 ms` window, `rms_half < 5e-3` guard).
    V1_1Checkpoint6Mono,
    /// `checkpoint7` scorer: preserves `V1_1Checkpoint6Mono` primary frozen-criteria gates while adding
    /// independent multi-pitch salience, reference-vs-dry contour fidelity, and resonance-vs-excitation separation.
    V2_0MultiPitchAndContour,
    /// `checkpoint8` scorer: preserves all `v1.0.0`, `v1.1.0`, and `v2.0.0` metrics while adding explicit
    /// independent pitch-coverage decomposition (`reference_voiced_frames`, `reconstructed_voiced_frames`,
    /// `jointly_voiced_frames`, `correct_jointly_voiced_frames`, `missed_reference_voicing`,
    /// `false_reconstructed_voicing`, conditional pitch accuracy vs `correct_reference_pitch_coverage`,
    /// and explicit `null` handling on silence / zero-denominator cases).
    V2_1PitchCoverage,
}

impl ScorerVersion {
    pub const fn version_id(self) -> &'static str {
        match self {
            Self::V1_0Checkpoint5Mono => "v1.0.0-checkpoint5-mono",
            Self::V1_1Checkpoint6Mono => "v1.1.0-checkpoint6-mono",
            Self::V2_0MultiPitchAndContour => "v2.0.0-multipitch-contour-resonance",
            Self::V2_1PitchCoverage => "v2.1.0-multipitch-contour-coverage-resonance",
        }
    }

    pub const fn includes_v2_diagnostics(self) -> bool {
        matches!(
            self,
            Self::V2_0MultiPitchAndContour | Self::V2_1PitchCoverage
        )
    }

    pub const fn algorithm_summary(self) -> &'static str {
        match self {
            Self::V1_0Checkpoint5Mono => {
                "Monophonic YIN CMNDF (60 ms window, 10 ms hop, fixed 32-2000 Hz bounds, full-window RMS >= 5e-3 only)"
            }
            Self::V1_1Checkpoint6Mono => {
                "Capability-bounded monophonic YIN CMNDF (60/85 ms window, 10 ms hop, capability F0 bounds, full + first-half RMS >= 5e-3 pre-onset silence guard)"
            }
            Self::V2_0MultiPitchAndContour => {
                "Primary gate: v1.1.0 capability-bounded YIN CMNDF; Diagnostic suite: iterative harmonic-salience multi-pitch (K<=4, zero octave folding), reference-vs-dry pitch/velocity/envelope contour comparator, and causal decaying physical resonance vs false excitation classifier"
            }
            Self::V2_1PitchCoverage => {
                "Primary gate: v1.1.0 capability-bounded YIN CMNDF; Diagnostic suite: iterative harmonic-salience multi-pitch (K<=4, zero octave folding), explicit pitch-coverage decomposition (reference/reconstructed/jointly/correct voiced frames, missed reference voicing, false reconstructed voicing, conditional pitch accuracy vs total reference pitch coverage, explicit null on zero denominator), reference-vs-dry contour comparator, and causal decaying physical resonance vs false excitation classifier"
            }
        }
    }
}

fn default_pitch_placement_label() -> String {
    "off".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScorerIdentity {
    pub scorer_version: String,
    pub primary_gate_scorer_version: String,
    pub criteria_version: String,
    pub criteria_sha256: String,
    pub allow_octave_folding: bool,
    pub uses_dtw: bool,
    pub manual_refinement_applied: bool,
    pub auto_pitch_correction_applied: bool,
    #[serde(default = "default_pitch_placement_label")]
    pub pitch_placement_mode: String,
    pub algorithm_summary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MultiPitchEvaluationReport {
    pub max_polyphony: usize,
    pub expected_event_count: usize,
    pub detected_event_count: usize,
    pub multi_pitch_precision: Option<f64>,
    pub multi_pitch_recall: Option<f64>,
    pub multi_pitch_offset_precision: Option<f64>,
    pub multi_pitch_offset_recall: Option<f64>,
    pub polyphonic_overlap_expected_count: usize,
    pub polyphonic_overlap_matched_count: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchCoverageReport {
    pub comparison_basis: String,
    pub pitch_tolerance_cents: f64,
    pub zero_denominator_policy: String,
    pub total_frames: usize,
    pub reference_voiced_frames: usize,
    pub reconstructed_voiced_frames: usize,
    pub jointly_voiced_frames: usize,
    pub correct_jointly_voiced_frames: usize,
    pub missed_reference_voicing: usize,
    pub false_reconstructed_voicing: usize,
    pub reference_unvoiced_frames: usize,
    pub conditional_pitch_accuracy: Option<f64>,
    pub correct_reference_pitch_coverage: Option<f64>,
    pub missed_reference_voicing_rate: Option<f64>,
    pub false_reconstructed_voicing_rate: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContourEvaluationReport {
    pub comparison_basis: String,
    pub total_frames: usize,
    pub reference_voiced_frames: usize,
    pub dry_voiced_frames: usize,
    pub both_voiced_frames: usize,
    pub reconstructed_voiced_frames: usize,
    pub jointly_voiced_frames: usize,
    pub correct_jointly_voiced_frames: usize,
    pub missed_reference_voicing: usize,
    pub false_reconstructed_voicing: usize,
    pub voicing_agreement_rate: f64,
    pub conditional_pitch_accuracy: Option<f64>,
    pub correct_reference_pitch_coverage: Option<f64>,
    pub contour_within_50c_rate: Option<f64>,
    pub contour_within_25c_rate: Option<f64>,
    pub contour_cents_mae: Option<f64>,
    pub contour_median_abs_cents: Option<f64>,
    pub contour_raw_octave_error_rate: Option<f64>,
    pub pitch_velocity_correlation: Option<f64>,
    pub envelope_correlation: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResonanceExcitationReport {
    pub evaluation_basis: String,
    pub outside_nominal_frames: usize,
    pub total_outside_voiced_frames: usize,
    pub total_outside_voiced_rate: Option<f64>,
    pub physical_resonance_frames: usize,
    pub physical_resonance_rate: Option<f64>,
    pub false_excitation_frames: usize,
    pub false_excitation_rate: Option<f64>,
    pub unprompted_attack_frames: usize,
    pub spurious_pitch_frames: usize,
    pub silent_hallucination_frames: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NoteMismatchEntry {
    pub expected_index: usize,
    pub kind: String,
    pub expected_onset_s: f64,
    pub expected_offset_s: f64,
    pub expected_hz: Option<f64>,
    pub overlaps_simultaneous_note: bool,
    pub mono_matched: bool,
    pub mono_detected_onset_s: Option<f64>,
    pub mono_detected_offset_s: Option<f64>,
    pub mono_detected_hz: Option<f64>,
    pub mono_onset_err_ms: Option<f64>,
    pub mono_offset_err_ms: Option<f64>,
    pub mono_cents_err: Option<f64>,
    pub multi_pitch_matched: bool,
    pub multi_detected_onset_s: Option<f64>,
    pub multi_detected_offset_s: Option<f64>,
    pub multi_detected_hz: Option<f64>,
    pub classification: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnmatchedDetectedEntry {
    pub detector: String,
    pub detected_index: usize,
    pub start_s: f64,
    pub end_s: f64,
    pub median_hz: f64,
    pub classification: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaseMismatchTable {
    pub case_id: String,
    pub scorer_version: String,
    pub expected_notes: Vec<NoteMismatchEntry>,
    pub unmatched_detected_notes: Vec<UnmatchedDetectedEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CaseQualificationResult {
    pub case_id: String,
    pub source_catalog_id: String,
    pub display_family: String,
    pub provenance_class: String,
    pub partition: String,
    pub analyzer_used: String,
    pub renderer_model_id: String,
    pub asset_provenance_status: String,
    pub technical_status: String,
    pub musical_status: String,
    pub application_surface_status: String,
    pub human_review_status: String,
    pub overall_automated_status: String,
    pub detail: String,
    pub sample_rate: Option<u32>,
    pub frame_count: Option<usize>,
    pub original_sha256: Option<String>,
    pub cue_packet_sha256: Option<String>,
    pub dry_output_sha256: Option<String>,
    pub pitched_precision: Option<f64>,
    pub pitched_recall: Option<f64>,
    pub pitched_offset_precision: Option<f64>,
    pub pitched_offset_recall: Option<f64>,
    pub continuous_pitch_frame_accuracy: Option<f64>,
    pub continuous_pitch_octave_error_rate: Option<f64>,
    pub unpitched_precision: Option<f64>,
    pub unpitched_recall: Option<f64>,
    pub false_voicing_unvoiced_rate: Option<f64>,
    pub false_voicing_silent_rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multi_pitch: Option<MultiPitchEvaluationReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch_coverage: Option<PitchCoverageReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contour: Option<ContourEvaluationReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resonance_vs_excitation: Option<ResonanceExcitationReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mismatch_table_path: Option<String>,
    #[serde(default)]
    pub executed_application_surfaces: Vec<String>,
    #[serde(default)]
    pub unverified_application_surfaces: Vec<String>,
    pub artifacts_dir: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct QualificationRunReport {
    pub schema_version: String,
    pub manifest_version: String,
    pub criteria_version: String,
    pub scorer_identity: ScorerIdentity,
    pub total_cases: usize,
    pub pass_count: usize,
    pub fail_count: usize,
    pub blocked_count: usize,
    pub not_run_count: usize,
    pub all_required_automated_passed: bool,
    pub human_review_status: String,
    pub cases: Vec<CaseQualificationResult>,
}
