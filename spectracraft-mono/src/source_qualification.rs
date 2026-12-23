// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Manifest-driven recorded-source qualification runner and independent Rust scorer.
//!
//! Enforces strict separation between:
//! - Catalog presence & renderer class
//! - Synthetic engineering controls vs real recorded performances
//! - Technical contract gates vs musical targets vs human listening review (`NOT RUN`)
//! - Missing local recording assets (`BLOCKED`, never silently substituted)

use crate::{
    digest, dsp,
    pipeline::{self, PostDryPipelineConfig},
    qa,
    region_edit::{self, DryRegionEdit, RegionFixAction},
    reperform::{self, EvidenceStatus, Performance, VoicingControls},
    studio_catalog::{self, mic_catalog, surface_catalog, SourceEntry},
    write_wav, Result,
};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::TAU,
    path::{Path, PathBuf},
};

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

fn find_catalog_source<'a>(
    sources: &'a [SourceEntry],
    id: &str,
) -> Option<(usize, &'a SourceEntry)> {
    sources.iter().enumerate().find(|(_, s)| s.id == id)
}

/// Deterministic built-in synthetic engineering controls (never substitute for real recordings).
fn synthesize_builtin_control(
    asset_id: &str,
    sample_rate: u32,
    frame_count: usize,
) -> Option<Vec<f32>> {
    let fs = f64::from(sample_rate);
    match asset_id {
        "builtin:ctrl_guitar_plucked_arpeggio" => {
            let notes: [(f64, f64, f64); 4] = [
                (0.15, 0.65, 196.0),
                (0.70, 1.20, 246.94),
                (1.25, 1.75, 293.66),
                (1.80, 2.40, 392.0),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset;
                    let lt = offset as f64 / fs;
                    let attack = (lt / 0.008).min(1.0);
                    let decay = (-lt / 0.35).exp();
                    let rel = if i + 480 > end {
                        (end - i) as f64 / 480.0
                    } else {
                        1.0
                    };
                    let val = 0.28
                        * attack
                        * decay
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.48 * (TAU * 2.0 * hz * lt).sin()
                            + 0.22 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_bass_low_register" => {
            let notes: [(f64, f64, f64); 2] = [(0.15, 0.90, 41.20), (1.00, 1.75, 55.0)];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let lt = offset as f64 / fs;
                    let env = (lt / 0.012).min(1.0) * (-lt / 0.55).exp();
                    let val =
                        0.35 * env * ((TAU * hz * lt).sin() + 0.35 * (TAU * 2.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_vocal_sustained_vowel" => {
            let notes: [(f64, f64, f64); 2] = [(0.15, 0.95, 440.0), (1.05, 1.85, 523.25)];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset;
                    let lt = offset as f64 / fs;
                    let attack = (lt / 0.03).min(1.0);
                    let rel = if i + 960 > end {
                        (end - i) as f64 / 960.0
                    } else {
                        1.0
                    };
                    let val = 0.28
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.42 * (TAU * 2.0 * hz * lt).sin()
                            + 0.18 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_unpitched_percussion_clicks" => {
            let onsets = [0.20_f64, 0.70, 1.20];
            let mut out = vec![0.0_f32; frame_count];
            let mut rng = 0x517c_c1b7_2722_0a95_u64;
            for onset in onsets {
                let start = (onset * fs).round() as usize;
                let len = (0.08 * fs).round() as usize;
                let end = (start + len).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let lt = offset as f64 / fs;
                    rng = rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let u = ((rng >> 32) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;
                    *sample += (0.45 * (-lt / 0.015).exp() * u) as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_true_silence" => Some(vec![0.0_f32; frame_count]),
        "builtin:ctrl_guitar_semitone_legato" => {
            // Contiguous 1-semitone legato fretted phrase (E4 -> F4 -> F#4 -> G4) with no silent gaps
            let notes: [(f64, f64, f64); 4] = [
                (0.15, 0.55, 329.63),
                (0.55, 0.95, 349.23),
                (0.95, 1.35, 369.99),
                (1.35, 1.85, 392.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            let mut phase = 0.0_f64;
            for (i, slot) in out.iter_mut().enumerate() {
                let t = i as f64 / fs;
                if let Some(&(onset, offset, hz)) =
                    notes.iter().find(|&&(on, off, _)| t >= on && t < off)
                {
                    let lt = t - onset;
                    let rem = offset - t;
                    let attack = if (onset - 0.15).abs() < 1e-6 {
                        (lt / 0.008).min(1.0)
                    } else {
                        0.82 + 0.18 * (lt / 0.010).min(1.0)
                    };
                    let decay = (-lt / 0.45).exp();
                    let rel = if (offset - 1.85).abs() < 1e-6 && rem < 0.015 {
                        (rem / 0.015).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    phase += TAU * hz / fs;
                    let val = 0.27
                        * attack
                        * decay
                        * rel
                        * (phase.sin()
                            + 0.46 * (2.0 * phase).sin()
                            + 0.24 * (3.0 * phase).sin()
                            + 0.12 * (4.0 * phase).sin());
                    *slot = val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_bowed_cello_sustained" => {
            // Open-string bowed cello phrase (G2 98.00 Hz, D3 146.83 Hz, A3 220.00 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.80, 98.00),
                (0.90, 1.55, 146.83),
                (1.65, 2.30, 220.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.035).min(1.0);
                    let rel = if i + 1200 > end {
                        (end - i) as f64 / 1200.0
                    } else {
                        1.0
                    };
                    let val = 0.26
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.52 * (TAU * 2.0 * hz * lt).sin()
                            + 0.31 * (TAU * 3.0 * hz * lt).sin()
                            + 0.18 * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_woodwind_flute_sustained" => {
            // Concert flute sustained phrase (C5 523.25 Hz, D5 587.33 Hz, E5 659.25 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.75, 523.25),
                (0.85, 1.45, 587.33),
                (1.55, 2.15, 659.25),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.025).min(1.0);
                    let rel = if i + 960 > end {
                        (end - i) as f64 / 960.0
                    } else {
                        1.0
                    };
                    let val = 0.27
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.28 * (TAU * 2.0 * hz * lt).sin()
                            + 0.11 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_brass_tuba_low_register" => {
            // Low brass sustained phrase (D1 36.71 Hz, F1 43.65 Hz, Bb1 58.27 Hz) below 75 Hz guitar floor
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.85, 36.71),
                (0.95, 1.65, 43.65),
                (1.75, 2.45, 58.27),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.030).min(1.0);
                    let rel = if i + 1200 > end {
                        (end - i) as f64 / 1200.0
                    } else {
                        1.0
                    };
                    let val = 0.30
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.55 * (TAU * 2.0 * hz * lt).sin()
                            + 0.32 * (TAU * 3.0 * hz * lt).sin()
                            + 0.16 * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_woodwind_piccolo_high_register" => {
            // High woodwind sustained phrase (G6 1567.98 Hz, C7 2093.00 Hz, E7 2637.02 Hz) above 1400 Hz guitar ceiling
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.75, 1567.98),
                (0.85, 1.45, 2093.00),
                (1.55, 2.15, 2637.02),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.015).min(1.0);
                    let rel = if i + 720 > end {
                        (end - i) as f64 / 720.0
                    } else {
                        1.0
                    };
                    let val = 0.27
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.24 * (TAU * 2.0 * hz * lt).sin()
                            + 0.09 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_percussion_vibraphone_pitched" => {
            // Tuned mallet percussion strikes (C4 261.63 Hz, E4 329.63 Hz, G4 392.00 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.80, 261.63),
                (0.90, 1.55, 329.63),
                (1.65, 2.30, 392.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.004).min(1.0);
                    let decay = (-lt / 0.55).exp();
                    let rel = if i + 720 > end {
                        (end - i) as f64 / 720.0
                    } else {
                        1.0
                    };
                    // Vibraphone bar fundamental + 4f tuned overtone
                    let val = 0.30
                        * attack
                        * decay
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.28 * (-lt / 0.18).exp() * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn cents_diff(a_hz: f64, b_hz: f64) -> f64 {
    if a_hz <= 0.0 || b_hz <= 0.0 {
        return f64::INFINITY;
    }
    1200.0 * (a_hz / b_hz).log2().abs()
}

/// Independent YIN-style CMNDF frame pitch estimator operating strictly on rendered audio.
/// Performs no octave folding, no pitch correction, and no DTW.
#[cfg(test)]
#[allow(dead_code)]
fn estimate_audio_frame_f0_hz_with_guard(
    frame: &[f32],
    rate: u32,
    min_hz: f64,
    max_hz: f64,
    require_first_half_rms: bool,
) -> Option<f64> {
    let n = frame.len();
    let half = n / 2;
    if n < 64 || half < 32 || rate == 0 {
        return None;
    }
    let rms = (frame
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / n as f64)
        .sqrt();
    if rms < 5e-3 {
        return None;
    }
    if require_first_half_rms {
        // YIN integrates diff[tau] over `frame[..half]`. If `frame[..half]` is pre-onset silence while
        // a note enters in `frame[half..n]`, `diff[1..k]` is identically 0.0 and would hallucinate
        // high-frequency pitch before physical note onset. Require active energy in the reference half.
        let rms_half = (frame[..half]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / half as f64)
            .sqrt();
        if rms_half < 5e-3 {
            return None;
        }
    }

    let fs = f64::from(rate);
    let min_lag = ((fs / max_hz).floor() as usize).max(2);
    let max_lag = ((fs / min_hz).ceil() as usize).min(half.saturating_sub(1));
    if min_lag >= max_lag {
        return None;
    }

    let mut diff = vec![0.0_f64; max_lag + 1];
    for tau in 1..=max_lag {
        let mut sum = 0.0_f64;
        for i in 0..half {
            let d = f64::from(frame[i]) - f64::from(frame[i + tau]);
            sum += d * d;
        }
        diff[tau] = sum;
    }

    let mut cmndf = vec![1.0_f64; max_lag + 1];
    let mut running = 0.0_f64;
    for tau in 1..=max_lag {
        running += diff[tau];
        cmndf[tau] = if running > 1e-18 {
            diff[tau] * (tau as f64) / running
        } else {
            1.0
        };
    }

    let threshold = 0.22;
    let mut best_tau: Option<usize> = None;
    let mut tau = min_lag;
    while tau <= max_lag {
        if cmndf[tau] < threshold {
            while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                tau += 1;
            }
            best_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    let tau0 = best_tau?;
    let refined = if tau0 > min_lag && tau0 < max_lag {
        let y0 = cmndf[tau0 - 1];
        let y1 = cmndf[tau0];
        let y2 = cmndf[tau0 + 1];
        let denom = y0 - 2.0 * y1 + y2;
        if denom.abs() > 1e-12 {
            (tau0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            tau0 as f64
        }
    } else {
        tau0 as f64
    };
    if refined <= 0.0 {
        return None;
    }
    Some(fs / refined)
}

#[derive(Clone, Debug)]
struct DetectedAudioNote {
    start_s: f64,
    end_s: f64,
    median_hz: f64,
}

fn capability_scorer_window_and_bounds(
    source_cap: reperform::SourceAnalysisCapability,
) -> (usize, f64, f64) {
    match source_cap.f0_bounds_hz() {
        Some((floor, ceil)) => {
            let need_deep_win = floor < 35.0;
            let win_ms = if need_deep_win { 85 } else { 60 };
            let min_hz = if need_deep_win { 26.0 } else { 32.0 };
            let max_hz = if ceil > 2000.0 { 4300.0 } else { 2000.0 };
            (win_ms, min_hz, max_hz)
        }
        None => (60, 32.0, 2000.0),
    }
}

fn compute_audio_pitch_frames_with_bounds(
    dry: &[f32],
    rate: u32,
    win_ms: usize,
    min_hz: f64,
    max_hz: f64,
    require_first_half_rms: bool,
) -> Vec<(f64, Option<f64>)> {
    let hop = ((rate as usize) / 100).max(1); // 10 ms hop
    let win = ((rate as usize) * win_ms / 1000).max(256);
    let half = win / 2;
    if dry.len() < win || win < 64 || half < 32 || rate == 0 {
        return Vec::new();
    }
    let fs = f64::from(rate);
    let min_lag = ((fs / max_hz).floor() as usize).max(2);
    let max_lag = ((fs / min_hz).ceil() as usize).min(half.saturating_sub(1));
    if min_lag >= max_lag {
        return dry
            .windows(win)
            .step_by(hop)
            .enumerate()
            .map(|(k, _)| ((k * hop + half) as f64 / fs, None))
            .collect();
    }

    // Exact algebraic YIN difference function via f64 FFT linear cross-correlation:
    // For a[0..half] = frame[0..half] (zero-padded to N >= win) and b[0..win] = frame[0..win],
    // circular correlation R[tau] = (1/N) * IFFT(conj(FFT(a)) * FFT(b))[tau] equals
    // sum_{i=0..half-1} frame[i] * frame[i + tau] with zero wraparound for all 0 <= tau <= half.
    let nfft = win.next_power_of_two();
    let inv_nfft = 1.0 / (nfft as f64);
    let mut planner = FftPlanner::<f64>::new();
    let fft_fwd = planner.plan_fft_forward(nfft);
    let fft_inv = planner.plan_fft_inverse(nfft);
    let scratch_len = fft_fwd
        .get_inplace_scratch_len()
        .max(fft_inv.get_inplace_scratch_len());
    let mut fft_a = vec![Complex::new(0.0, 0.0); nfft];
    let mut fft_b = vec![Complex::new(0.0, 0.0); nfft];
    let mut scratch = vec![Complex::new(0.0, 0.0); scratch_len];
    let mut ps = vec![0.0_f64; win + 1];
    let mut diff = vec![0.0_f64; max_lag + 1];
    let mut cmndf = vec![1.0_f64; max_lag + 1];

    let mut frames = Vec::with_capacity((dry.len() - win) / hop + 1);
    let mut pos = 0usize;
    while pos + win <= dry.len() {
        let center_s = (pos + half) as f64 / fs;
        let frame = &dry[pos..pos + win];
        ps[0] = 0.0;
        for (i, &s) in frame.iter().enumerate() {
            let x = f64::from(s);
            ps[i + 1] = ps[i] + x * x;
        }
        let rms = (ps[win] / win as f64).sqrt();
        let rms_half = (ps[half] / half as f64).sqrt();
        if rms < 5e-3 || (require_first_half_rms && rms_half < 5e-3) {
            frames.push((center_s, None));
            pos += hop;
            continue;
        }

        for i in 0..half {
            let x = f64::from(frame[i]);
            fft_a[i] = Complex::new(x, 0.0);
            fft_b[i] = Complex::new(x, 0.0);
        }
        for i in half..win {
            fft_a[i] = Complex::new(0.0, 0.0);
            fft_b[i] = Complex::new(f64::from(frame[i]), 0.0);
        }
        fft_a[win..].fill(Complex::new(0.0, 0.0));
        fft_b[win..].fill(Complex::new(0.0, 0.0));

        fft_fwd.process_with_scratch(&mut fft_a, &mut scratch);
        fft_fwd.process_with_scratch(&mut fft_b, &mut scratch);
        for k in 0..nfft {
            fft_b[k] = fft_a[k].conj() * fft_b[k];
        }
        fft_inv.process_with_scratch(&mut fft_b, &mut scratch);

        let e0 = ps[half];
        cmndf[0] = 1.0;
        let mut running = 0.0_f64;
        for tau in 1..=max_lag {
            let e_tau = ps[tau + half] - ps[tau];
            let r_tau = fft_b[tau].re * inv_nfft;
            let d = (e0 + e_tau - 2.0 * r_tau).max(0.0);
            diff[tau] = d;
            running += d;
            cmndf[tau] = if running > 1e-18 {
                d * (tau as f64) / running
            } else {
                1.0
            };
        }

        let threshold = 0.22;
        let mut best_tau: Option<usize> = None;
        let mut tau = min_lag;
        while tau <= max_lag {
            if cmndf[tau] < threshold {
                while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                best_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        let f0 = best_tau.and_then(|tau0| {
            let refined = if tau0 > min_lag && tau0 < max_lag {
                let y0 = cmndf[tau0 - 1];
                let y1 = cmndf[tau0];
                let y2 = cmndf[tau0 + 1];
                let denom = y0 - 2.0 * y1 + y2;
                if denom.abs() > 1e-12 {
                    (tau0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    tau0 as f64
                }
            } else {
                tau0 as f64
            };
            (refined > 0.0).then_some(fs / refined)
        });

        frames.push((center_s, f0));
        pos += hop;
    }
    frames
}

#[cfg(test)]
fn compute_audio_pitch_frames(dry: &[f32], rate: u32) -> Vec<(f64, Option<f64>)> {
    compute_audio_pitch_frames_with_bounds(dry, rate, 60, 32.0, 2000.0, true)
}

/// Independent capability-aware YIN frame pitch stream on rendered `dry` audio under a specific
/// [`ScorerVersion`], allowing identical-scorer evaluation across `checkpoint5`, `checkpoint6`, and `checkpoint7`.
fn compute_audio_pitch_frames_for_scorer(
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
    version: ScorerVersion,
) -> Vec<(f64, Option<f64>)> {
    match version {
        ScorerVersion::V1_0Checkpoint5Mono => {
            compute_audio_pitch_frames_with_bounds(dry, rate, 60, 32.0, 2000.0, false)
        }
        ScorerVersion::V1_1Checkpoint6Mono
        | ScorerVersion::V2_0MultiPitchAndContour
        | ScorerVersion::V2_1PitchCoverage => {
            let (win_ms, min_hz, max_hz) = capability_scorer_window_and_bounds(source_cap);
            compute_audio_pitch_frames_with_bounds(dry, rate, win_ms, min_hz, max_hz, true)
        }
    }
}

fn compute_audio_pitch_frames_for_capability(
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
) -> Vec<(f64, Option<f64>)> {
    compute_audio_pitch_frames_for_scorer(dry, rate, source_cap, ScorerVersion::V1_1Checkpoint6Mono)
}

/// Segment independent monophonic pitched events directly from rendered dry audio (no cue trust).
///
/// Scope limitation: this detector tracks a single dominant F0 per frame via YIN CMNDF and
/// segments non-overlapping monophonic note plateaus (splitting on >= 20 ms unvoiced gaps or
/// sustained > 80-cent pitch steps so 1-semitone 100-cent legato transitions separate cleanly).
/// Simultaneous polyphonic chords/dyads are NOT multi-pitch decomposed here.
fn detect_audio_pitched_events(frames: &[(f64, Option<f64>)]) -> Vec<DetectedAudioNote> {
    let mut events = Vec::new();
    let mut cur_start: Option<f64> = None;
    let mut cur_end = 0.0_f64;
    let mut cur_hz: Vec<f64> = Vec::new();
    let mut gap_frames = 0usize;

    let flush = |events: &mut Vec<DetectedAudioNote>,
                 start: &mut Option<f64>,
                 end: f64,
                 hzs: &mut Vec<f64>| {
        if let Some(s) = start.take() {
            if hzs.len() >= 3 && (end - s) >= 0.03 {
                hzs.sort_by(|a, b| a.total_cmp(b));
                let med = hzs[hzs.len() / 2];
                events.push(DetectedAudioNote {
                    start_s: s,
                    end_s: end,
                    median_hz: med,
                });
            }
            hzs.clear();
        }
    };

    for (idx, &(t, f0_opt)) in frames.iter().enumerate() {
        match f0_opt {
            Some(hz) => {
                if cur_start.is_some() && !cur_hz.is_empty() {
                    let mut tmp = cur_hz.clone();
                    tmp.sort_by(|a, b| a.total_cmp(b));
                    let med = tmp[tmp.len() / 2];
                    let step = cents_diff(hz, med);
                    let sustained_semitone_step = step > 80.0
                        && frames
                            .get(idx + 1)
                            .and_then(|&(_, next_opt)| next_opt)
                            .is_some_and(|next_hz| {
                                cents_diff(next_hz, med) > 80.0 && cents_diff(next_hz, hz) <= 45.0
                            });
                    if step > 120.0 || sustained_semitone_step {
                        flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
                    }
                }
                if cur_start.is_none() {
                    // Center of 60ms window is ~25-30ms after physical onset; step back 20ms for onset estimate
                    cur_start = Some((t - 0.020).max(0.0));
                }
                cur_end = t + 0.020;
                cur_hz.push(hz);
                gap_frames = 0;
            }
            None => {
                if cur_start.is_some() {
                    gap_frames += 1;
                    if gap_frames >= 2 {
                        flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
                        gap_frames = 0;
                    }
                }
            }
        }
    }
    flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
    events
}

/// Independent one-to-one monophonic pitched event matcher operating on generated `dry_a` audio
/// (no octave folding, no DTW, no cue-only shortcut). Simultaneous chordal/polyphonic notes
/// are not multi-pitch evaluated; simultaneous expected notes cannot both match a single
/// monophonic frame stream and will report reduced recall until polyphonic scoring exists.
fn score_pitched_events_from_audio(
    expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
    criteria: &PitchedNoteCriteria,
) -> (f64, f64, f64, f64) {
    let detected = detect_audio_pitched_events(frames);
    if expected.is_empty() && detected.is_empty() {
        return (1.0, 1.0, 1.0, 1.0);
    }
    if expected.is_empty() {
        return (0.0, 1.0, 0.0, 1.0);
    }
    if detected.is_empty() {
        return (1.0, 0.0, 1.0, 0.0);
    }

    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used_cand = vec![false; detected.len()];
    let mut matched_onset = 0usize;
    let mut matched_offset = 0usize;

    for exp in expected {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let mut best: Option<(usize, f64)> = None;
        for (idx, note) in detected.iter().enumerate() {
            if used_cand[idx] {
                continue;
            }
            let onset_err = (note.start_s - exp.onset_s).abs();
            if onset_err > onset_tol_s {
                continue;
            }
            let cents = cents_diff(note.median_hz, exp_hz);
            if cents <= criteria.pitch_tolerance_cents {
                let cost = onset_err * 1000.0 + cents;
                if best.is_none_or(|(_, c)| cost < c) {
                    best = Some((idx, cost));
                }
            }
        }
        if let Some((idx, _)) = best {
            used_cand[idx] = true;
            matched_onset += 1;
            let dur = (exp.offset_s - exp.onset_s).max(0.0);
            let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
                .max(dur * criteria.offset_tolerance_duration_fraction);
            if (detected[idx].end_s - exp.offset_s).abs() <= off_tol {
                matched_offset += 1;
            }
        }
    }

    let prec = matched_onset as f64 / detected.len() as f64;
    let rec = matched_onset as f64 / expected.len() as f64;
    let off_prec = matched_offset as f64 / detected.len() as f64;
    let off_rec = matched_offset as f64 / expected.len() as f64;
    (prec, rec, off_prec, off_rec)
}

/// Independent continuous voiced-pitch frame accuracy and raw octave-error rate on `dry_a`.
fn score_continuous_voiced_pitch(
    expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
    criteria: &ContinuousVoicedPitchCriteria,
) -> Option<(f64, f64)> {
    let mut total = 0usize;
    let mut accurate = 0usize;
    let mut octave_errors = 0usize;

    for exp in expected {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let dur = (exp.offset_s - exp.onset_s).max(0.0);
        let margin = (dur * 0.12).min(0.035);
        let lo = exp.onset_s + margin;
        let hi = exp.offset_s - margin;
        if hi <= lo {
            continue;
        }
        for &(t, f0_opt) in frames {
            if t < lo || t > hi {
                continue;
            }
            match f0_opt {
                Some(hz) => {
                    total += 1;
                    let cents = cents_diff(hz, exp_hz);
                    if cents <= criteria.pitch_tolerance_cents {
                        accurate += 1;
                    } else if cents_diff(hz, exp_hz * 2.0) <= criteria.pitch_tolerance_cents
                        || cents_diff(hz, exp_hz * 0.5) <= criteria.pitch_tolerance_cents
                    {
                        octave_errors += 1;
                    }
                }
                None => {
                    if criteria.count_unresolved_as_incorrect {
                        total += 1;
                    }
                }
            }
        }
    }
    if total == 0 {
        return None;
    }
    Some((
        accurate as f64 / total as f64,
        octave_errors as f64 / total as f64,
    ))
}

/// Independent false-voicing rate on frames outside all expected pitched intervals
/// (with a 60 ms acoustic decay guard after pitched offsets).
fn score_unvoiced_false_voicing_rate(
    pitched_expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
) -> Option<f64> {
    let mut unvoiced_total = 0usize;
    let mut false_voiced = 0usize;
    for &(t, f0_opt) in frames {
        let inside_pitched = pitched_expected
            .iter()
            .any(|e| t >= (e.onset_s - 0.030).max(0.0) && t <= e.offset_s + 0.065);
        if !inside_pitched {
            unvoiced_total += 1;
            if f0_opt.is_some() {
                false_voiced += 1;
            }
        }
    }
    if unvoiced_total == 0 {
        return None;
    }
    Some(false_voiced as f64 / unvoiced_total as f64)
}

const MULTI_PITCH_MAX_POLYPHONY: usize = 4;

/// Independent iterative harmonic-salience multi-pitch frame estimator operating strictly on PCM audio.
/// Extracts up to `MULTI_PITCH_MAX_POLYPHONY` simultaneous fundamentals per 10 ms hop without
/// reading engine cues, performing octave folding, or applying DTW.
fn estimate_multi_pitch_frames(
    audio: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
) -> Vec<(f64, Vec<f64>)> {
    if rate == 0 || audio.is_empty() {
        return Vec::new();
    }
    let (win_ms, min_hz, max_hz) = capability_scorer_window_and_bounds(source_cap);
    let hop = ((rate as usize) / 100).max(1);
    let win = ((rate as usize) * win_ms / 1000).max(256);
    if audio.len() < win {
        return Vec::new();
    }
    let nfft = (win * 4).next_power_of_two().max(8192);
    let fs = f64::from(rate);
    let df = fs / nfft as f64;
    let max_eval_hz = (max_hz * 4.0).clamp(5000.0, 12_000.0).min(fs * 0.45);
    let max_bin = ((max_eval_hz / df).floor() as usize).min(nfft / 2 - 1);
    let hann = dsp::hann(win);
    let win_scale = 2.0 / hann.iter().sum::<f64>().max(1e-9);
    let pad_bins = (nfft / win).max(2);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut fft_buf = vec![Complex::new(0.0, 0.0); nfft];
    let mut fft_scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
    let mut res_mag = vec![0.0_f64; max_bin + 2];

    let mut f0_grid = Vec::new();
    let mut g_hz = min_hz.max(24.0);
    let step_ratio = 2.0_f64.powf(1.0 / 48.0); // 25 cents
    while g_hz <= max_hz {
        f0_grid.push(g_hz);
        g_hz *= step_ratio;
    }

    let main_lobe_hz = 2.2 * fs / win as f64;
    let mut out = Vec::with_capacity((audio.len() - win) / hop + 1);
    let half = win / 2;
    let mut pos = 0usize;
    while pos + win <= audio.len() {
        let center_s = (pos + half) as f64 / fs;
        let slice = &audio[pos..pos + win];
        let rms = (slice
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / win as f64)
            .sqrt();
        let rms_half = (slice[..half]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / half as f64)
            .sqrt();
        if !rms.is_finite() || rms < 5e-3 || !rms_half.is_finite() || rms_half < 5e-3 {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }

        let mean = slice.iter().map(|&s| f64::from(s)).sum::<f64>() / win as f64;
        for (i, &s) in slice.iter().enumerate() {
            fft_buf[i] = Complex::new((f64::from(s) - mean) * hann[i], 0.0);
        }
        fft_buf[win..].fill(Complex::new(0.0, 0.0));
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);

        let mut init_max = 0.0_f64;
        let mut init_power = 0.0_f64;
        for (b, slot) in res_mag.iter_mut().enumerate().take(max_bin + 2) {
            let m = if b == 0 {
                0.0
            } else {
                fft_buf[b].norm() * win_scale
            };
            *slot = m;
            if b >= 1 && b <= max_bin {
                init_max = init_max.max(m);
                init_power += m * m;
            }
        }
        if init_max < 2.5e-3 || init_power < 1e-9 {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }

        // Guard against broadband aperiodic noise: require top spectral peaks to concentrate energy.
        let mut sorted_bins = res_mag[1..=max_bin].to_vec();
        if sorted_bins.is_empty() {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }
        sorted_bins.sort_by(|a, b| b.total_cmp(a));
        let top_bins = (pad_bins * 16).max(16).min(sorted_bins.len());
        let top_power: f64 = sorted_bins[..top_bins].iter().map(|v| v * v).sum();
        let median_bin = sorted_bins[sorted_bins.len() / 2].max(1e-12);
        if top_power / init_power < 0.42 || init_max / median_bin < 6.0 {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }

        // Extract genuine spectral local maxima ONCE on the un-notched Hann spectrum so
        // iterative harmonic subtraction never fabricates cliff peaks at notch boundaries.
        let min_partial = init_max * 0.035;
        let mut peaks: Vec<(f64, f64)> = Vec::new(); // (refined_hz, residual_amp)
        for b in 2..max_bin {
            let m = res_mag[b];
            if m >= min_partial && m > res_mag[b - 1] && m >= res_mag[b + 1] {
                let pk_hz = dsp::refined_bin(&res_mag, b) * df;
                if pk_hz >= min_hz * 0.85 && pk_hz <= max_eval_hz {
                    peaks.push((pk_hz, m));
                }
            }
        }
        if peaks.is_empty() {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }
        let init_peak_power: f64 = peaks.iter().map(|&(_, a)| a * a).sum::<f64>().max(1e-12);

        let mut selected_f0s: Vec<f64> = Vec::new();
        let mut first_voice_score = 0.0_f64;
        for voice_idx in 0..MULTI_PITCH_MAX_POLYPHONY {
            let res_peak_power: f64 = peaks.iter().map(|&(_, a)| a * a).sum();
            let res_max = peaks.iter().map(|&(_, a)| a).fold(0.0_f64, f64::max);
            if res_peak_power < init_peak_power * 0.04 || res_max < init_max * 0.10 {
                break;
            }

            let mut best_cand: Option<(f64, f64)> = None;
            for &cand_f0 in &f0_grid {
                if selected_f0s
                    .iter()
                    .any(|&prev| cents_diff(cand_f0, prev) < 85.0)
                {
                    continue;
                }
                let collides_overtone = selected_f0s
                    .iter()
                    .any(|&prev| (2..=6).any(|m| cents_diff(cand_f0, prev * m as f64) < 42.0));

                let max_h = ((max_eval_hz / cand_f0).floor() as usize).clamp(1, 8);
                let mut odd_sal = 0.0_f64;
                let mut even_sal = 0.0_f64;
                let mut h1_amp = 0.0_f64;
                let mut h2_amp = 0.0_f64;
                let mut h3_amp = 0.0_f64;
                let mut hits = 0usize;
                let mut ref_num = 0.0_f64;
                let mut ref_den = 0.0_f64;

                for h in 1..=max_h {
                    let target = cand_f0 * h as f64;
                    let mut best_pk: Option<(f64, f64)> = None;
                    for &(pk_hz, pk_amp) in &peaks {
                        if pk_amp < min_partial {
                            continue;
                        }
                        if (pk_hz - target).abs() <= (target * 0.022).max(main_lobe_hz * 0.65)
                            && cents_diff(pk_hz, target) <= 34.0
                            && best_pk.is_none_or(|(_, ba)| pk_amp > ba)
                        {
                            best_pk = Some((pk_hz, pk_amp));
                        }
                    }
                    if let Some((pk_hz, pk_val)) = best_pk {
                        let w = 1.0 / (h as f64).powf(0.52);
                        let sal = pk_val * w;
                        if h == 1 {
                            h1_amp = pk_val;
                        } else if h == 2 {
                            h2_amp = pk_val;
                        } else if h == 3 {
                            h3_amp = pk_val;
                        }
                        if h % 2 == 1 {
                            odd_sal += sal;
                        } else {
                            even_sal += sal;
                        }
                        hits += 1;
                        ref_num += (pk_hz / h as f64) * sal;
                        ref_den += sal;
                    }
                }

                let strong_single_f0 = h1_amp >= res_max * 0.62 && h1_amp >= init_max * 0.14;
                let valid_missing_f0 = voice_idx == 0
                    && h2_amp >= init_max * 0.15
                    && h3_amp >= init_max * 0.12
                    && hits >= 3;
                if hits == 0
                    || (!strong_single_f0 && hits < 2)
                    || (h1_amp < init_max * 0.08 && !valid_missing_f0)
                {
                    continue;
                }
                if voice_idx > 0 && h1_amp < init_max * 0.12 {
                    continue;
                }
                if collides_overtone && (h1_amp < init_max * 0.20 || hits < 2) {
                    continue;
                }

                let raw_sal = odd_sal + even_sal;
                let odd_share = odd_sal / raw_sal.max(1e-12);
                let subharm_guard = if odd_share < 0.16 {
                    0.18
                } else if odd_share < 0.26 {
                    0.62
                } else {
                    1.0
                };

                // Anti-octave-up guard: penalize `cand_f0` if odd half-harmonics (`0.5, 1.5, 2.5 * cand_f0`)
                // carry real unexplained spectral peak energy (meaning true fundamental is `cand_f0 / 2`).
                let mut half_odd_sal = 0.0_f64;
                if cand_f0 * 0.5 >= min_hz {
                    for half_h in [0.5, 1.5, 2.5, 3.5] {
                        let target = cand_f0 * half_h;
                        if target > max_eval_hz {
                            break;
                        }
                        let mut pk = 0.0_f64;
                        for &(pk_hz, pk_amp) in &peaks {
                            if pk_amp >= min_partial && cents_diff(pk_hz, target) <= 34.0 {
                                pk = pk.max(pk_amp);
                            }
                        }
                        if pk >= min_partial {
                            half_odd_sal += pk / (2.0 * half_h).powf(0.52);
                        }
                    }
                }
                let octave_up_guard = if half_odd_sal > raw_sal * 0.22 {
                    0.28
                } else {
                    1.0
                };

                let score = raw_sal * subharm_guard * octave_up_guard;
                let f0_ref = if ref_den > 0.0 {
                    (ref_num / ref_den).clamp(min_hz, max_hz)
                } else {
                    cand_f0
                };
                if best_cand.is_none_or(|(_, bs)| score > bs) {
                    best_cand = Some((f0_ref, score));
                }
            }

            let min_req_score = if voice_idx == 0 {
                init_max * 0.24
            } else {
                (init_max * 0.32).max(first_voice_score * 0.26)
            };
            let Some((winner_hz, winner_score)) = best_cand else {
                break;
            };
            if winner_score < min_req_score {
                break;
            }
            if voice_idx == 0 {
                first_voice_score = winner_score;
            }
            selected_f0s.push(winner_hz);

            // Subtract energy explained by harmonics `1..=12` of `winner_hz`: remove `h=1` completely,
            // and subtract physical harmonic roll-off from `h>=2` so unshared partials vanish below
            // `min_partial` while genuine octave-doubled voices retain excess energy.
            let winner_h1 = peaks
                .iter()
                .filter(|&&(hz, _)| {
                    (hz - winner_hz).abs() <= (winner_hz * 0.022).max(main_lobe_hz)
                        || cents_diff(hz, winner_hz) <= 38.0
                })
                .map(|&(_, a)| a)
                .fold(0.0_f64, f64::max)
                .max(init_max * 0.25);
            for (pk_hz, pk_amp) in &mut peaks {
                for h in 1..=12usize {
                    let fh = winner_hz * h as f64;
                    if fh > max_eval_hz * 1.03 {
                        break;
                    }
                    let hz_tol = (fh * 0.024).max(main_lobe_hz * 1.25);
                    if (*pk_hz - fh).abs() <= hz_tol || cents_diff(*pk_hz, fh) <= 40.0 {
                        if h == 1 {
                            *pk_amp = 0.0;
                        } else {
                            let explained = winner_h1 * 1.25 / (h as f64).powf(0.65);
                            *pk_amp = (*pk_amp - explained).max(0.0);
                        }
                        break;
                    }
                }
            }
        }
        selected_f0s.sort_by(f64::total_cmp);
        out.push((center_s, selected_f0s));
        pos += hop;
    }
    out
}

/// Link frame-level multi-pitch detections into overlapping note events (supporting chords/dyads).
fn detect_multi_pitch_events(frames: &[(f64, Vec<f64>)]) -> Vec<DetectedAudioNote> {
    struct ActiveTrack {
        start_s: f64,
        end_s: f64,
        hzs: Vec<f64>,
        last_hz: f64,
        gap_frames: usize,
    }

    let mut completed: Vec<DetectedAudioNote> = Vec::new();
    let mut active: Vec<ActiveTrack> = Vec::new();

    let finalize_track = |tr: ActiveTrack, out: &mut Vec<DetectedAudioNote>| {
        if tr.hzs.len() >= 5 && (tr.end_s - tr.start_s) >= 0.045 {
            let mut sorted = tr.hzs;
            sorted.sort_by(f64::total_cmp);
            out.push(DetectedAudioNote {
                start_s: tr.start_s,
                end_s: tr.end_s,
                median_hz: sorted[sorted.len() / 2],
            });
        }
    };

    for &(t, ref f0s) in frames {
        let mut matched_f0 = vec![false; f0s.len()];
        let mut matched_tr = vec![false; active.len()];

        // Greedily associate closest `(track, f0)` pairs within <= 58 cents.
        loop {
            let mut best_pair: Option<(usize, usize, f64)> = None;
            for (ti, tr) in active.iter().enumerate() {
                if matched_tr[ti] {
                    continue;
                }
                for (fi, &hz) in f0s.iter().enumerate() {
                    if matched_f0[fi] {
                        continue;
                    }
                    let c = cents_diff(hz, tr.last_hz);
                    if c <= 58.0 && best_pair.is_none_or(|(_, _, bc)| c < bc) {
                        best_pair = Some((ti, fi, c));
                    }
                }
            }
            let Some((ti, fi, _)) = best_pair else {
                break;
            };
            matched_tr[ti] = true;
            matched_f0[fi] = true;
            active[ti].end_s = t + 0.020;
            active[ti].last_hz = f0s[fi];
            active[ti].hzs.push(f0s[fi]);
            active[ti].gap_frames = 0;
        }

        // Advance gap counter on unmatched active tracks and flush tracks that ended.
        let mut surviving = Vec::with_capacity(active.len() + f0s.len());
        for (ti, mut tr) in active.into_iter().enumerate() {
            if matched_tr[ti] {
                surviving.push(tr);
            } else {
                tr.gap_frames += 1;
                if tr.gap_frames >= 2 {
                    finalize_track(tr, &mut completed);
                } else {
                    surviving.push(tr);
                }
            }
        }

        // Spawn new tracks for newly entering voices.
        for (fi, &hz) in f0s.iter().enumerate() {
            if !matched_f0[fi] {
                surviving.push(ActiveTrack {
                    start_s: (t - 0.020).max(0.0),
                    end_s: t + 0.020,
                    hzs: vec![hz],
                    last_hz: hz,
                    gap_frames: 0,
                });
            }
        }
        active = surviving;
    }

    for tr in active {
        finalize_track(tr, &mut completed);
    }
    completed.sort_by(|a, b| {
        a.start_s
            .total_cmp(&b.start_s)
            .then_with(|| a.median_hz.total_cmp(&b.median_hz))
    });
    completed
}

fn match_notes_detailed(
    expected: &[&ExpectedEvent],
    detected: &[DetectedAudioNote],
    criteria: &PitchedNoteCriteria,
) -> (Vec<Option<usize>>, Vec<bool>, usize, usize) {
    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used = vec![false; detected.len()];
    let mut exp_to_det = vec![None; expected.len()];
    let mut matched_onset = 0usize;
    let mut matched_offset = 0usize;

    for (ei, exp) in expected.iter().enumerate() {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let mut best: Option<(usize, f64)> = None;
        for (di, note) in detected.iter().enumerate() {
            if used[di] {
                continue;
            }
            let onset_err = (note.start_s - exp.onset_s).abs();
            if onset_err > onset_tol_s {
                continue;
            }
            let cents = cents_diff(note.median_hz, exp_hz);
            if cents <= criteria.pitch_tolerance_cents {
                let cost = onset_err * 1000.0 + cents;
                if best.is_none_or(|(_, bc)| cost < bc) {
                    best = Some((di, cost));
                }
            }
        }
        if let Some((di, _)) = best {
            used[di] = true;
            exp_to_det[ei] = Some(di);
            matched_onset += 1;
            let dur = (exp.offset_s - exp.onset_s).max(0.0);
            let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
                .max(dur * criteria.offset_tolerance_duration_fraction);
            if (detected[di].end_s - exp.offset_s).abs() <= off_tol {
                matched_offset += 1;
            }
        }
    }
    (exp_to_det, used, matched_onset, matched_offset)
}

fn evaluate_multi_pitch_and_mismatch_table(
    case_id: &str,
    scorer_version: ScorerVersion,
    expected: &[&ExpectedEvent],
    mono_frames: &[(f64, Option<f64>)],
    multi_frames: &[(f64, Vec<f64>)],
    criteria: &PitchedNoteCriteria,
) -> (MultiPitchEvaluationReport, CaseMismatchTable) {
    let mono_detected = detect_audio_pitched_events(mono_frames);
    let multi_detected = detect_multi_pitch_events(multi_frames);

    let (mono_map, mono_used, _, _) = match_notes_detailed(expected, &mono_detected, criteria);
    let (multi_map, multi_used, multi_on, multi_off) =
        match_notes_detailed(expected, &multi_detected, criteria);

    let overlaps: Vec<bool> = expected
        .iter()
        .enumerate()
        .map(|(i, a)| {
            expected.iter().enumerate().any(|(j, b)| {
                i != j && a.onset_s < b.offset_s - 0.025 && b.onset_s < a.offset_s - 0.025
            })
        })
        .collect();

    let poly_exp_count = overlaps.iter().filter(|&&o| o).count();
    let poly_matched_count = overlaps
        .iter()
        .enumerate()
        .filter(|&(i, &o)| o && multi_map[i].is_some())
        .count();

    let (mp_prec, mp_rec, mp_off_prec, mp_off_rec) = if expected.is_empty() {
        (None, None, None, None)
    } else if multi_detected.is_empty() {
        (Some(1.0), Some(0.0), Some(1.0), Some(0.0))
    } else {
        (
            Some(multi_on as f64 / multi_detected.len() as f64),
            Some(multi_on as f64 / expected.len() as f64),
            Some(multi_off as f64 / multi_detected.len() as f64),
            Some(multi_off as f64 / expected.len() as f64),
        )
    };

    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut expected_rows = Vec::with_capacity(expected.len());
    for (ei, exp) in expected.iter().enumerate() {
        let dur = (exp.offset_s - exp.onset_s).max(0.0);
        let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
            .max(dur * criteria.offset_tolerance_duration_fraction);
        let mono_det = mono_map[ei].map(|di| &mono_detected[di]);
        let multi_det = multi_map[ei].map(|di| &multi_detected[di]);

        let classification = if let Some(md) = mono_det {
            let off_delta = md.end_s - exp.offset_s;
            if off_delta.abs() <= off_tol {
                "matched_exact"
            } else if off_delta > off_tol {
                "matched_onset_post_offset_resonance"
            } else {
                "matched_onset_early_cutoff"
            }
        } else if multi_det.is_some() {
            if overlaps[ei] {
                "polyphonic_masked_in_mono_matched_in_multipitch"
            } else {
                "matched_in_multipitch_only"
            }
        } else if let Some(exp_hz) = exp.hz {
            let has_oct = mono_detected.iter().any(|d| {
                (d.start_s - exp.onset_s).abs() <= onset_tol_s
                    && (cents_diff(d.median_hz, exp_hz * 2.0) <= criteria.pitch_tolerance_cents
                        || cents_diff(d.median_hz, exp_hz * 0.5) <= criteria.pitch_tolerance_cents)
            });
            if has_oct {
                "octave_error"
            } else {
                "missed_event"
            }
        } else {
            "missed_event"
        };

        expected_rows.push(NoteMismatchEntry {
            expected_index: ei,
            kind: exp.kind.clone(),
            expected_onset_s: exp.onset_s,
            expected_offset_s: exp.offset_s,
            expected_hz: exp.hz,
            overlaps_simultaneous_note: overlaps[ei],
            mono_matched: mono_det.is_some(),
            mono_detected_onset_s: mono_det.map(|d| d.start_s),
            mono_detected_offset_s: mono_det.map(|d| d.end_s),
            mono_detected_hz: mono_det.map(|d| d.median_hz),
            mono_onset_err_ms: mono_det.map(|d| (d.start_s - exp.onset_s) * 1000.0),
            mono_offset_err_ms: mono_det.map(|d| (d.end_s - exp.offset_s) * 1000.0),
            mono_cents_err: mono_det
                .zip(exp.hz)
                .map(|(d, eh)| cents_diff(d.median_hz, eh)),
            multi_pitch_matched: multi_det.is_some(),
            multi_detected_onset_s: multi_det.map(|d| d.start_s),
            multi_detected_offset_s: multi_det.map(|d| d.end_s),
            multi_detected_hz: multi_det.map(|d| d.median_hz),
            classification: classification.to_string(),
        });
    }

    let mut unmatched_rows = Vec::new();
    for (di, det) in mono_detected.iter().enumerate() {
        if mono_used[di] {
            continue;
        }
        let continues_active = expected.iter().any(|e| {
            e.hz.is_some_and(|eh| {
                det.start_s >= e.onset_s
                    && det.start_s <= e.offset_s + 0.050
                    && cents_diff(det.median_hz, eh) <= 65.0
            })
        });
        let post_offset_resonance = expected.iter().any(|e| {
            e.hz.is_some_and(|eh| {
                det.start_s > e.offset_s
                    && det.start_s <= e.offset_s + 1.25
                    && (cents_diff(det.median_hz, eh) <= 65.0
                        || cents_diff(det.median_hz, eh * 2.0) <= 65.0)
            })
        });
        let cls = if continues_active {
            "over_segmented_continuation"
        } else if post_offset_resonance {
            "post_offset_sympathetic_resonance"
        } else {
            "spurious_false_excitation"
        };
        unmatched_rows.push(UnmatchedDetectedEntry {
            detector: "mono_yin_v1_1".to_string(),
            detected_index: di,
            start_s: det.start_s,
            end_s: det.end_s,
            median_hz: det.median_hz,
            classification: cls.to_string(),
        });
    }
    for (di, det) in multi_detected.iter().enumerate() {
        if multi_used[di] {
            continue;
        }
        let post_offset_resonance = expected.iter().any(|e| {
            e.hz.is_some_and(|eh| {
                det.start_s >= e.onset_s
                    && det.start_s <= e.offset_s + 1.25
                    && (cents_diff(det.median_hz, eh) <= 65.0
                        || cents_diff(det.median_hz, eh * 2.0) <= 65.0)
            })
        });
        unmatched_rows.push(UnmatchedDetectedEntry {
            detector: "multi_pitch_salience_v2_0".to_string(),
            detected_index: di,
            start_s: det.start_s,
            end_s: det.end_s,
            median_hz: det.median_hz,
            classification: if post_offset_resonance {
                "post_offset_or_sustained_partial_resonance".to_string()
            } else {
                "spurious_false_excitation".to_string()
            },
        });
    }

    (
        MultiPitchEvaluationReport {
            max_polyphony: MULTI_PITCH_MAX_POLYPHONY,
            expected_event_count: expected.len(),
            detected_event_count: multi_detected.len(),
            multi_pitch_precision: mp_prec,
            multi_pitch_recall: mp_rec,
            multi_pitch_offset_precision: mp_off_prec,
            multi_pitch_offset_recall: mp_off_rec,
            polyphonic_overlap_expected_count: poly_exp_count,
            polyphonic_overlap_matched_count: poly_matched_count,
        },
        CaseMismatchTable {
            case_id: case_id.to_string(),
            scorer_version: scorer_version.version_id().to_string(),
            expected_notes: expected_rows,
            unmatched_detected_notes: unmatched_rows,
        },
    )
}

fn pearson_corr(xs: &[f64], ys: &[f64]) -> Option<f64> {
    if xs.len() != ys.len() || xs.len() < 3 {
        return None;
    }
    let n = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let mut num = 0.0_f64;
    let mut vx = 0.0_f64;
    let mut vy = 0.0_f64;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    let den = (vx * vy).sqrt();
    if den <= 1e-15 {
        return None;
    }
    Some((num / den).clamp(-1.0, 1.0))
}

/// Explicit frame-level pitch-coverage decomposition from aligned `(reference, reconstructed)` F0 streams.
///
/// Enforces:
/// - `missed_reference_voicing = reference_voiced_frames - jointly_voiced_frames`
/// - `false_reconstructed_voicing = reconstructed_voiced_frames - jointly_voiced_frames`
/// - `conditional_pitch_accuracy = correct_jointly_voiced_frames / jointly_voiced_frames` (`None` when `0`)
/// - `correct_reference_pitch_coverage = correct_jointly_voiced_frames / reference_voiced_frames` (`None` when `0`)
pub fn evaluate_pitch_coverage_from_frames(
    ref_frames: &[(f64, Option<f64>)],
    rec_frames: &[(f64, Option<f64>)],
    pitch_tolerance_cents: f64,
) -> PitchCoverageReport {
    let total_frames = ref_frames.len().min(rec_frames.len());
    let mut reference_voiced_frames = 0usize;
    let mut reconstructed_voiced_frames = 0usize;
    let mut jointly_voiced_frames = 0usize;
    let mut correct_jointly_voiced_frames = 0usize;

    for i in 0..total_frames {
        let r_opt = ref_frames[i].1;
        let d_opt = rec_frames[i].1;
        if r_opt.is_some() {
            reference_voiced_frames += 1;
        }
        if d_opt.is_some() {
            reconstructed_voiced_frames += 1;
        }
        if let (Some(r), Some(d)) = (r_opt, d_opt) {
            jointly_voiced_frames += 1;
            if cents_diff(d, r) <= pitch_tolerance_cents {
                correct_jointly_voiced_frames += 1;
            }
        }
    }

    let missed_reference_voicing = reference_voiced_frames.saturating_sub(jointly_voiced_frames);
    let false_reconstructed_voicing =
        reconstructed_voiced_frames.saturating_sub(jointly_voiced_frames);
    let reference_unvoiced_frames = total_frames.saturating_sub(reference_voiced_frames);

    PitchCoverageReport {
        comparison_basis:
            "independent_acoustic_reference_vs_reconstructed_yin_v1_1_no_octave_folding".to_string(),
        pitch_tolerance_cents,
        zero_denominator_policy: "explicit_null_when_denominator_zero_no_nan_no_octave_folding"
            .to_string(),
        total_frames,
        reference_voiced_frames,
        reconstructed_voiced_frames,
        jointly_voiced_frames,
        correct_jointly_voiced_frames,
        missed_reference_voicing,
        false_reconstructed_voicing,
        reference_unvoiced_frames,
        conditional_pitch_accuracy: (jointly_voiced_frames > 0)
            .then(|| correct_jointly_voiced_frames as f64 / jointly_voiced_frames as f64),
        correct_reference_pitch_coverage: (reference_voiced_frames > 0)
            .then(|| correct_jointly_voiced_frames as f64 / reference_voiced_frames as f64),
        missed_reference_voicing_rate: (reference_voiced_frames > 0)
            .then(|| missed_reference_voicing as f64 / reference_voiced_frames as f64),
        false_reconstructed_voicing_rate: (reference_unvoiced_frames > 0)
            .then(|| false_reconstructed_voicing as f64 / reference_unvoiced_frames as f64),
    }
}

pub fn evaluate_pitch_coverage(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
) -> PitchCoverageReport {
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let dry_frames = compute_audio_pitch_frames_for_capability(dry, rate, source_cap);
    evaluate_pitch_coverage_from_frames(&ref_frames, &dry_frames, 50.0)
}

/// Independent continuous pitch-contour, expression-velocity (bend/vibrato), and envelope comparator
/// between original `reference` PCM and rendered `dry` PCM (kept distinct from human ground-truth JAMS).
pub fn evaluate_reference_vs_dry_contour(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
) -> ContourEvaluationReport {
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let dry_frames = compute_audio_pitch_frames_for_capability(dry, rate, source_cap);
    let coverage = evaluate_pitch_coverage_from_frames(&ref_frames, &dry_frames, 50.0);
    let len = coverage.total_frames;
    let ref_voiced = coverage.reference_voiced_frames;
    let dry_voiced = coverage.reconstructed_voiced_frames;
    let both_voiced = coverage.jointly_voiced_frames;
    let within_50c = coverage.correct_jointly_voiced_frames;

    let mut agree_voicing = 0usize;
    let mut within_25c = 0usize;
    let mut oct_errors = 0usize;
    let mut non_oct_cents: Vec<f64> = Vec::new();
    let mut all_cents: Vec<f64> = Vec::new();

    for i in 0..len {
        let r_opt = ref_frames[i].1;
        let d_opt = dry_frames[i].1;
        if r_opt.is_some() == d_opt.is_some() {
            agree_voicing += 1;
        }
        if let (Some(r), Some(d)) = (r_opt, d_opt) {
            let c = cents_diff(d, r);
            all_cents.push(c);
            if c <= 25.0 {
                within_25c += 1;
            }
            if (c - 1200.0).abs() <= 100.0 || (c - 2400.0).abs() <= 120.0 {
                oct_errors += 1;
            } else {
                non_oct_cents.push(c);
            }
        }
    }

    // Evaluate bend/vibrato/transition pitch-velocity correlation on expressive contiguous voiced runs.
    let mut vel_ref = Vec::new();
    let mut vel_dry = Vec::new();
    let mut idx = 0usize;
    while idx < len {
        if ref_frames[idx].1.is_none() || dry_frames[idx].1.is_none() {
            idx += 1;
            continue;
        }
        let start = idx;
        while idx < len && ref_frames[idx].1.is_some() && dry_frames[idx].1.is_some() {
            idx += 1;
        }
        let end = idx;
        if end - start >= 6 {
            let r_run: Vec<f64> = (start..end).filter_map(|k| ref_frames[k].1).collect();
            let d_run: Vec<f64> = (start..end).filter_map(|k| dry_frames[k].1).collect();
            let run_len = r_run.len().min(d_run.len());
            if run_len >= 6 {
                let r_min = r_run[..run_len]
                    .iter()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                let r_max = r_run[..run_len].iter().copied().fold(0.0_f64, f64::max);
                let span_cents = cents_diff(r_max, r_min);
                // Include expressive runs (>= 16 cents span: vibrato, bends, slides, expressive portamento)
                // that are free of octave jumps inside the run.
                if (16.0..=700.0).contains(&span_cents) {
                    for k in 0..(run_len - 2) {
                        let dr = 1200.0 * (r_run[k + 2] / r_run[k]).log2();
                        let dd = 1200.0 * (d_run[k + 2] / d_run[k]).log2();
                        if dr.abs() <= 250.0 && dd.abs() <= 250.0 {
                            vel_ref.push(dr);
                            vel_dry.push(dd);
                        }
                    }
                }
            }
        }
    }
    let pitch_velocity_correlation = if vel_ref.len() >= 4 {
        let n = vel_ref.len() as f64;
        let mr = vel_ref.iter().sum::<f64>() / n;
        let vr = vel_ref.iter().map(|v| (v - mr).powi(2)).sum::<f64>() / n;
        let md = vel_dry.iter().sum::<f64>() / n;
        let vd = vel_dry.iter().map(|v| (v - md).powi(2)).sum::<f64>() / n;
        if vr.sqrt() >= 1.5 && vd.sqrt() < 0.15 {
            Some(0.0)
        } else {
            pearson_corr(&vel_ref, &vel_dry)
        }
    } else {
        None
    };

    // 10 ms RMS envelope correlation
    let hop = ((rate as usize) / 100).max(1);
    let n_env = reference.len().min(dry.len()) / hop;
    let mut ref_env = Vec::with_capacity(n_env);
    let mut dry_env = Vec::with_capacity(n_env);
    for k in 0..n_env {
        let a = k * hop;
        let b = a + hop;
        let r_rms = (reference[a..b]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        let d_rms = (dry[a..b]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        ref_env.push(r_rms);
        dry_env.push(d_rms);
    }

    let contour_median_abs_cents = if !all_cents.is_empty() {
        all_cents.sort_by(f64::total_cmp);
        Some(all_cents[all_cents.len() / 2])
    } else {
        None
    };

    ContourEvaluationReport {
        comparison_basis:
            "independent_acoustic_reference_vs_dry_yin_v1_1 (distinct from external human annotations)"
                .to_string(),
        total_frames: len,
        reference_voiced_frames: ref_voiced,
        dry_voiced_frames: dry_voiced,
        both_voiced_frames: both_voiced,
        reconstructed_voiced_frames: dry_voiced,
        jointly_voiced_frames: both_voiced,
        correct_jointly_voiced_frames: within_50c,
        missed_reference_voicing: coverage.missed_reference_voicing,
        false_reconstructed_voicing: coverage.false_reconstructed_voicing,
        voicing_agreement_rate: if len > 0 {
            agree_voicing as f64 / len as f64
        } else {
            1.0
        },
        conditional_pitch_accuracy: coverage.conditional_pitch_accuracy,
        correct_reference_pitch_coverage: coverage.correct_reference_pitch_coverage,
        contour_within_50c_rate: (both_voiced > 0).then(|| within_50c as f64 / both_voiced as f64),
        contour_within_25c_rate: (both_voiced > 0).then(|| within_25c as f64 / both_voiced as f64),
        contour_cents_mae: (!non_oct_cents.is_empty())
            .then(|| non_oct_cents.iter().sum::<f64>() / non_oct_cents.len() as f64),
        contour_median_abs_cents,
        contour_raw_octave_error_rate: (both_voiced > 0)
            .then(|| oct_errors as f64 / both_voiced as f64),
        pitch_velocity_correlation,
        envelope_correlation: pearson_corr(&ref_env, &dry_env),
    }
}

/// Separate legitimate physical resonance (causal, monotonically decaying post-offset modal/sympathetic
/// release corroborated by reference acoustic energy) from false excitation (unprompted energy attacks,
/// spurious unrelated pitches, or hallucinations during reference silence).
pub fn evaluate_resonance_vs_false_excitation(
    pitched_expected: &[&ExpectedEvent],
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
    dry_mono_frames: &[(f64, Option<f64>)],
    dry_multi_frames: &[(f64, Vec<f64>)],
) -> ResonanceExcitationReport {
    let rms_at = |buf: &[f32], t_s: f64| -> f64 {
        if rate == 0 || buf.is_empty() {
            return 0.0;
        }
        let half = ((rate as usize) / 50).max(1); // +/- 20 ms (40 ms acoustic support)
        let center = ((t_s * f64::from(rate)).round() as usize).min(buf.len() - 1);
        let lo = center.saturating_sub(half);
        let hi = (center + half).min(buf.len());
        if hi <= lo {
            return 0.0;
        }
        (buf[lo..hi]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / (hi - lo) as f64)
            .sqrt()
    };

    const REF_SILENCE_RMS: f64 = 2.0e-3;
    let mut outside_total = 0usize;
    let mut total_voiced = 0usize;
    let mut resonance_frames = 0usize;
    let mut false_exc_frames = 0usize;
    let mut unprompted_attack = 0usize;
    let mut spurious_pitch = 0usize;
    let mut silent_hallucination = 0usize;

    if !pitched_expected.is_empty() {
        let mut min_dry_rms_since_offset = vec![f64::INFINITY; pitched_expected.len()];
        let mut mp_cursor = 0usize;
        for &(t, mono_opt) in dry_mono_frames {
            while mp_cursor + 1 < dry_multi_frames.len()
                && (dry_multi_frames[mp_cursor + 1].0 - t).abs()
                    <= (dry_multi_frames[mp_cursor].0 - t).abs()
            {
                mp_cursor += 1;
            }
            let d_rms = rms_at(dry, t);
            for (ei, exp) in pitched_expected.iter().enumerate() {
                if t >= exp.offset_s && t <= exp.offset_s + 1.50 {
                    min_dry_rms_since_offset[ei] = min_dry_rms_since_offset[ei].min(d_rms);
                }
            }

            let inside_nominal = pitched_expected
                .iter()
                .any(|e| t >= (e.onset_s - 0.030).max(0.0) && t <= e.offset_s + 0.065);
            if inside_nominal {
                continue;
            }
            outside_total += 1;

            let active_hz: Option<f64> = mono_opt.or_else(|| {
                dry_multi_frames
                    .get(mp_cursor)
                    .filter(|&&(mt, _)| (mt - t).abs() <= 0.008)
                    .and_then(|(_, v)| v.first().copied())
            });
            let Some(hz) = active_hz else {
                continue;
            };
            total_voiced += 1;

            let r_rms = rms_at(reference, t);
            if r_rms < REF_SILENCE_RMS {
                false_exc_frames += 1;
                silent_hallucination += 1;
                continue;
            }

            // Check if `hz` is a causal decaying continuation of a recently ended expected note.
            let mut matched_causal = false;
            let mut had_pitch_match_but_reattacked = false;
            for (ei, exp) in pitched_expected.iter().enumerate() {
                let Some(exp_hz) = exp.hz else {
                    continue;
                };
                if t > exp.offset_s && t <= exp.offset_s + 1.50 {
                    let pitch_matches =
                        cents_diff(hz, exp_hz) <= 60.0 || cents_diff(hz, exp_hz * 2.0) <= 55.0;
                    if pitch_matches {
                        let min_seen = min_dry_rms_since_offset[ei];
                        // Allow <= +2.8 dB (1.38x) modal beating ripple; > +2.8 dB rise is a new excitation!
                        if d_rms <= min_seen * 1.38 + 1.5e-3 {
                            matched_causal = true;
                            break;
                        } else {
                            had_pitch_match_but_reattacked = true;
                        }
                    }
                }
            }

            if matched_causal {
                resonance_frames += 1;
            } else {
                false_exc_frames += 1;
                if had_pitch_match_but_reattacked {
                    unprompted_attack += 1;
                } else {
                    spurious_pitch += 1;
                }
            }
        }
        return ResonanceExcitationReport {
            evaluation_basis: "external_annotation_post_offset_vs_false_excitation".to_string(),
            outside_nominal_frames: outside_total,
            total_outside_voiced_frames: total_voiced,
            total_outside_voiced_rate: (outside_total > 0)
                .then(|| total_voiced as f64 / outside_total as f64),
            physical_resonance_frames: resonance_frames,
            physical_resonance_rate: (outside_total > 0)
                .then(|| resonance_frames as f64 / outside_total as f64),
            false_excitation_frames: false_exc_frames,
            false_excitation_rate: (outside_total > 0)
                .then(|| false_exc_frames as f64 / outside_total as f64),
            unprompted_attack_frames: unprompted_attack,
            spurious_pitch_frames: spurious_pitch,
            silent_hallucination_frames: silent_hallucination,
        };
    }

    // Unannotated / control fallback: compare dry voicing against reference unvoiced/silent intervals.
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let len = ref_frames.len().min(dry_mono_frames.len());
    let mut last_ref_voiced: Option<(f64, f64, f64)> = None; // (time_s, hz, min_dry_rms)
    for i in 0..len {
        let (t, r_opt) = ref_frames[i];
        let d_opt = dry_mono_frames[i].1;
        let d_rms = rms_at(dry, t);
        if let Some(r_hz) = r_opt {
            last_ref_voiced = Some((t, r_hz, d_rms));
            continue;
        }
        if let Some((_, _, ref mut min_r)) = last_ref_voiced {
            *min_r = (*min_r).min(d_rms);
        }
        outside_total += 1;
        let Some(d_hz) = d_opt else {
            continue;
        };
        total_voiced += 1;
        let r_rms = rms_at(reference, t);
        if r_rms < REF_SILENCE_RMS {
            false_exc_frames += 1;
            silent_hallucination += 1;
            continue;
        }
        if let Some((last_t, last_hz, min_r)) = last_ref_voiced {
            if t - last_t <= 0.35
                && cents_diff(d_hz, last_hz) <= 60.0
                && d_rms <= min_r * 1.38 + 1.5e-3
            {
                resonance_frames += 1;
            } else {
                false_exc_frames += 1;
                if cents_diff(d_hz, last_hz) <= 60.0 {
                    unprompted_attack += 1;
                } else {
                    spurious_pitch += 1;
                }
            }
        } else {
            false_exc_frames += 1;
            spurious_pitch += 1;
        }
    }

    ResonanceExcitationReport {
        evaluation_basis: "acoustic_reference_unvoiced_vs_dry_decay_and_excitation".to_string(),
        outside_nominal_frames: outside_total,
        total_outside_voiced_frames: total_voiced,
        total_outside_voiced_rate: (outside_total > 0)
            .then(|| total_voiced as f64 / outside_total as f64),
        physical_resonance_frames: resonance_frames,
        physical_resonance_rate: (outside_total > 0)
            .then(|| resonance_frames as f64 / outside_total as f64),
        false_excitation_frames: false_exc_frames,
        false_excitation_rate: (outside_total > 0)
            .then(|| false_exc_frames as f64 / outside_total as f64),
        unprompted_attack_frames: unprompted_attack,
        spurious_pitch_frames: spurious_pitch,
        silent_hallucination_frames: silent_hallucination,
    }
}

fn sanitize_tsv_cell(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c == '\t' || c == '\r' || c == '\n' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    if matches!(cleaned.chars().next(), Some('=' | '+' | '-' | '@')) {
        format!("'{cleaned}")
    } else {
        cleaned
    }
}

fn format_mismatch_table_tsv(table: &CaseMismatchTable) -> String {
    let mut lines = Vec::new();
    lines.push(
        "section\tindex_or_detector\tkind\tonset_s\toffset_s\thz\toverlaps\tmono_matched\tmono_onset_s\tmono_offset_s\tmono_hz\tmono_onset_err_ms\tmono_offset_err_ms\tmono_cents_err\tmulti_matched\tmulti_onset_s\tmulti_offset_s\tmulti_hz\tclassification"
            .to_string(),
    );
    let opt_f = |v: Option<f64>| v.map_or_else(|| "-".to_string(), |x| format!("{x:.4}"));
    for row in &table.expected_notes {
        lines.push(format!(
            "expected\t{}\t{}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.expected_index,
            sanitize_tsv_cell(&row.kind),
            row.expected_onset_s,
            row.expected_offset_s,
            opt_f(row.expected_hz),
            row.overlaps_simultaneous_note,
            row.mono_matched,
            opt_f(row.mono_detected_onset_s),
            opt_f(row.mono_detected_offset_s),
            opt_f(row.mono_detected_hz),
            opt_f(row.mono_onset_err_ms),
            opt_f(row.mono_offset_err_ms),
            opt_f(row.mono_cents_err),
            row.multi_pitch_matched,
            opt_f(row.multi_detected_onset_s),
            opt_f(row.multi_detected_offset_s),
            opt_f(row.multi_detected_hz),
            sanitize_tsv_cell(&row.classification),
        ));
    }
    for u in &table.unmatched_detected_notes {
        lines.push(format!(
            "unmatched_detected\t{}:{}\tpitched\t{:.6}\t{:.6}\t{:.4}\tfalse\tfalse\t-\t-\t-\t-\t-\t-\tfalse\t-\t-\t-\t{}",
            sanitize_tsv_cell(&u.detector),
            u.detected_index,
            u.start_s,
            u.end_s,
            u.median_hz,
            sanitize_tsv_cell(&u.classification),
        ));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Independent RMS-envelope transient detector for unpitched percussion scoring.
fn detect_energy_onsets_s(samples: &[f32], rate: u32) -> Vec<f64> {
    let hop = ((rate as usize) / 200).max(1); // 5 ms hop
    let win = hop * 2;
    let mut energies = Vec::new();
    let mut pos = 0usize;
    while pos + win <= samples.len() {
        let rms = (samples[pos..pos + win]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / win as f64)
            .sqrt();
        energies.push(rms);
        pos += hop;
    }
    let mut onsets = Vec::new();
    let min_gap_frames = 8; // 40 ms refractory
    let mut last_idx: Option<usize> = None;
    for i in 0..energies.len() {
        let prev = if i == 0 { 0.0 } else { energies[i - 1] };
        let curr = energies[i];
        if curr > 0.025 && curr > prev * 2.5 && last_idx.is_none_or(|l| i >= l + min_gap_frames) {
            onsets.push((i * hop) as f64 / f64::from(rate));
            last_idx = Some(i);
        }
    }
    onsets
}

fn score_unpitched_events(
    expected: &[&ExpectedEvent],
    dry: &[f32],
    rate: u32,
    criteria: &UnpitchedHitCriteria,
) -> (f64, f64) {
    let detected = detect_energy_onsets_s(dry, rate);
    if expected.is_empty() && detected.is_empty() {
        return (1.0, 1.0);
    }
    if expected.is_empty() {
        return (0.0, 1.0);
    }
    if detected.is_empty() {
        return (1.0, 0.0);
    }
    let tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used = vec![false; detected.len()];
    let mut matched = 0usize;
    for exp in expected {
        let mut best: Option<(usize, f64)> = None;
        for (idx, &t) in detected.iter().enumerate() {
            if used[idx] {
                continue;
            }
            let err = (t - exp.onset_s).abs();
            if err <= tol_s && best.is_none_or(|(_, e)| err < e) {
                best = Some((idx, err));
            }
        }
        if let Some((idx, _)) = best {
            used[idx] = true;
            matched += 1;
        }
    }
    (
        matched as f64 / detected.len() as f64,
        matched as f64 / expected.len() as f64,
    )
}

fn resolve_local_wav_path(case: &FixtureCase) -> Option<PathBuf> {
    if let Some(env_var) = &case.local_wav_env_var {
        if let Some(val) = std::env::var_os(env_var) {
            let p = PathBuf::from(val);
            if !p.as_os_str().is_empty() {
                return Some(p);
            }
        }
    }
    case.local_wav_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn f32_slice_sha256(samples: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for &s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    digest::sha256(&bytes)
}

pub fn build_scorer_identity(
    version: ScorerVersion,
    criteria_version: &str,
    criteria_sha256: &str,
    allow_octave_folding: bool,
) -> ScorerIdentity {
    build_scorer_identity_with_placement(
        version,
        criteria_version,
        criteria_sha256,
        allow_octave_folding,
        reperform::PitchPlacementMode::Off,
    )
}

pub fn build_scorer_identity_with_placement(
    version: ScorerVersion,
    criteria_version: &str,
    criteria_sha256: &str,
    allow_octave_folding: bool,
    pitch_placement_mode: reperform::PitchPlacementMode,
) -> ScorerIdentity {
    ScorerIdentity {
        scorer_version: version.version_id().to_string(),
        primary_gate_scorer_version: match version {
            ScorerVersion::V1_0Checkpoint5Mono => ScorerVersion::V1_0Checkpoint5Mono,
            ScorerVersion::V1_1Checkpoint6Mono
            | ScorerVersion::V2_0MultiPitchAndContour
            | ScorerVersion::V2_1PitchCoverage => ScorerVersion::V1_1Checkpoint6Mono,
        }
        .version_id()
        .to_string(),
        criteria_version: criteria_version.to_string(),
        criteria_sha256: criteria_sha256.to_string(),
        allow_octave_folding,
        uses_dtw: false,
        manual_refinement_applied: false,
        auto_pitch_correction_applied: pitch_placement_mode == reperform::PitchPlacementMode::On,
        pitch_placement_mode: pitch_placement_mode.as_str().to_string(),
        algorithm_summary: version.algorithm_summary().to_string(),
    }
}

pub fn run_qualification_campaign(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
) -> Result<QualificationRunReport> {
    run_qualification_campaign_with_options(
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
        ScorerVersion::V2_1PitchCoverage,
        reperform::PitchPlacementMode::Off,
    )
}

pub fn run_qualification_campaign_with_scorer(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
    scorer_version: ScorerVersion,
) -> Result<QualificationRunReport> {
    run_qualification_campaign_with_options(
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
        scorer_version,
        reperform::PitchPlacementMode::Off,
    )
}

pub fn run_qualification_campaign_with_options(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
    scorer_version: ScorerVersion,
    pitch_placement_mode: reperform::PitchPlacementMode,
) -> Result<QualificationRunReport> {
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let criteria_bytes = std::fs::read(criteria_path)?;
    let criteria_sha = digest::sha256(&criteria_bytes);
    let criteria: QualificationCriteria = serde_json::from_slice(&criteria_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    std::fs::create_dir_all(out_dir)?;

    let mut results = Vec::new();
    for case in &manifest.cases {
        if let Some(filter) = case_filter {
            if case.case_id != filter {
                continue;
            }
        }
        let res = evaluate_case(
            case,
            &criteria,
            &sources,
            &mics,
            &surfaces,
            out_dir,
            scorer_version,
            pitch_placement_mode,
        )?;
        results.push(res);
    }

    if let Some(filter) = case_filter {
        if results.is_empty() {
            return Err(format!("Qualification case '{filter}' not found in manifest").into());
        }
    }

    let pass_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "PASS")
        .count();
    let fail_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "FAIL")
        .count();
    let blocked_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "BLOCKED")
        .count();
    let not_run_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "NOT RUN")
        .count();

    let scorer_identity = build_scorer_identity_with_placement(
        scorer_version,
        &criteria.criteria_version,
        &criteria_sha,
        criteria.musical_targets.pitched_notes.allow_octave_folding,
        pitch_placement_mode,
    );

    let report = QualificationRunReport {
        schema_version: "1.0.0".to_string(),
        manifest_version: manifest.manifest_version,
        criteria_version: criteria.criteria_version,
        scorer_identity,
        total_cases: results.len(),
        pass_count,
        fail_count,
        blocked_count,
        not_run_count,
        all_required_automated_passed: fail_count == 0
            && blocked_count == 0
            && not_run_count == 0
            && !results.is_empty(),
        human_review_status: "NOT RUN".to_string(),
        cases: results,
    };

    let report_path = out_dir.join("qualification-report.json");
    let mut report_json = serde_json::to_string_pretty(&report)?;
    report_json.push('\n');
    std::fs::write(&report_path, report_json)?;
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn evaluate_case(
    case: &FixtureCase,
    criteria: &QualificationCriteria,
    sources: &[SourceEntry],
    mics: &[studio_catalog::MicEntry],
    surfaces: &[studio_catalog::SurfaceEntry],
    out_dir: &Path,
    scorer_version: ScorerVersion,
    pitch_placement_mode: reperform::PitchPlacementMode,
) -> Result<CaseQualificationResult> {
    let Some((source_idx, source_entry)) = find_catalog_source(sources, &case.source_catalog_id)
    else {
        let unverified: Vec<String> = case
            .required_application_surfaces
            .iter()
            .filter(|s| s.as_str() != "cli")
            .cloned()
            .collect();
        let app_status = if unverified.is_empty() {
            "PASS"
        } else {
            "PARTIAL"
        };
        return Ok(CaseQualificationResult {
            case_id: case.case_id.clone(),
            source_catalog_id: case.source_catalog_id.clone(),
            display_family: case.display_family.clone(),
            provenance_class: case.provenance_class.clone(),
            partition: case.partition.clone(),
            analyzer_used: "none".to_string(),
            renderer_model_id: "unknown".to_string(),
            asset_provenance_status: "FAIL".to_string(),
            technical_status: "FAIL".to_string(),
            musical_status: "NOT RUN".to_string(),
            application_surface_status: app_status.to_string(),
            human_review_status: "NOT RUN".to_string(),
            overall_automated_status: "FAIL".to_string(),
            detail: format!(
                "Catalog ID '{}' not found in source catalog",
                case.source_catalog_id
            ),
            sample_rate: None,
            frame_count: None,
            original_sha256: None,
            cue_packet_sha256: None,
            dry_output_sha256: None,
            pitched_precision: None,
            pitched_recall: None,
            pitched_offset_precision: None,
            pitched_offset_recall: None,
            continuous_pitch_frame_accuracy: None,
            continuous_pitch_octave_error_rate: None,
            unpitched_precision: None,
            unpitched_recall: None,
            false_voicing_unvoiced_rate: None,
            false_voicing_silent_rate: None,
            multi_pitch: None,
            pitch_coverage: None,
            contour: None,
            resonance_vs_excitation: None,
            mismatch_table_path: None,
            executed_application_surfaces: vec!["cli".to_string()],
            unverified_application_surfaces: unverified,
            artifacts_dir: None,
        });
    };

    let (samples, rate, orig_sha_before, orig_file_path): (Vec<f32>, u32, String, Option<PathBuf>) =
        if case.provenance_class == "synthetic_control" {
            let asset_id = case.asset_identifier.as_deref().unwrap_or("");
            let rate = case.expected_sample_rate.unwrap_or(48_000);
            let frames = case.expected_frame_count.unwrap_or(rate as usize * 2);
            let Some(buf) = synthesize_builtin_control(asset_id, rate, frames) else {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!("Unknown built-in synthetic control '{asset_id}'"),
                ));
            };
            let sha = f32_slice_sha256(&buf);
            (buf, rate, sha, None)
        } else {
            // Real recording: NEVER silently substitute another file or synthetic control!
            let Some(wav_path) = resolve_local_wav_path(case) else {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Real recording asset not supplied locally (set {} or local_wav_path in manifest); synthetic fallback forbidden.",
                        case.local_wav_env_var.as_deref().unwrap_or("local_wav_path")
                    ),
                ));
            };
            if !wav_path.exists() {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Real recording asset missing on disk at '{}'; synthetic fallback forbidden.",
                        wav_path.display()
                    ),
                ));
            }
            let raw_bytes = std::fs::read(&wav_path)?;
            let actual_sha = digest::sha256(&raw_bytes);
            if let Some(expected_sha) = &case.expected_wav_sha256 {
                if !expected_sha.eq_ignore_ascii_case(&actual_sha) {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Original WAV SHA-256 mismatch for '{}': expected {}, got {}",
                            wav_path.display(),
                            expected_sha,
                            actual_sha
                        ),
                    ));
                }
            }
            let (spec, buf) = qa::read_audio(&wav_path)?;
            if spec.channels == 0 || !buf.len().is_multiple_of(usize::from(spec.channels)) {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Malformed WAV channel layout for '{}': channels={}, scalar_samples={}",
                        wav_path.display(),
                        spec.channels,
                        buf.len()
                    ),
                ));
            }
            let actual_frames = buf.len() / usize::from(spec.channels);
            if let Some(expected_ch) = case.expected_channels {
                if spec.channels != expected_ch {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Expected explicit {expected_ch}-channel WAV metadata, got {} channels; silent channel conversion forbidden.",
                            spec.channels
                        ),
                    ));
                }
            }
            // Audit F14: the current mono qualification engine unconditionally requires 1-channel input,
            // even when case metadata declares expected_channels == 2.
            if spec.channels != 1 {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Mono qualification engine requires 1-channel WAV input, got {} channels (frames={}, expected_channels={:?}); silent stereo downmix or interleaved mono processing is forbidden.",
                        spec.channels,
                        actual_frames,
                        case.expected_channels
                    ),
                ));
            }
            if let Some(expected_sr) = case.expected_sample_rate {
                if spec.sample_rate != expected_sr {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Original WAV sample_rate mismatch for '{}': expected {} Hz, got {} Hz",
                            wav_path.display(),
                            expected_sr,
                            spec.sample_rate
                        ),
                    ));
                }
            }
            if let Some(expected_frames) = case.expected_frame_count {
                if actual_frames != expected_frames {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Original WAV frame_count mismatch for '{}': expected {} frames, got {} frames",
                            wav_path.display(),
                            expected_frames,
                            actual_frames
                        ),
                    ));
                }
            }
            (buf, spec.sample_rate, actual_sha, Some(wav_path))
        };

    // Audit H10: validate required capabilities against the source's implemented capability class.
    let source_cap = reperform::source_analysis_capability(source_entry);
    let unsupported_capabilities: Vec<String> = case
        .required_capabilities
        .iter()
        .filter(|req| !reperform::capability_supports_requirement(source_cap, req))
        .cloned()
        .collect();

    // Execute shared Rust source-aware analysis + dry synthesis.
    // Qualification invariant: NEVER apply manual `DryRenderInstructions` or `StraightenMode`
    // smoothing (`StraightenMode::Off`, `instructions: None`); qualify `PitchPlacementMode::Off` (A0)
    // and `PitchPlacementMode::On` (A1) independently and transparently.
    let (cues, analyzer_used_label) = reperform::analyze_for_source(&samples, rate, source_entry)?;
    let cues_json = serde_json::to_string_pretty(&cues)?;
    let cue_sha = digest::sha256(cues_json.as_bytes());
    let voicing = VoicingControls {
        pitch_placement_mode,
        ..VoicingControls::default()
    };
    debug_assert_eq!(voicing.straighten_mode, reperform::StraightenMode::Off);

    // Source-free round-trip render from serialized cues only (`instructions = None`)
    let cues_reloaded: Performance = serde_json::from_str(&cues_json)?;
    let dry_a =
        cues_reloaded.synthesize_dry_with_instructions(source_entry, &voicing, None, None)?;
    let dry_b =
        cues_reloaded.synthesize_dry_with_instructions(source_entry, &voicing, None, None)?;

    // Technical gates
    let mut tech_failures = Vec::new();
    if !unsupported_capabilities.is_empty() {
        tech_failures.push(format!(
            "Unimplemented required capability(ies) for '{}' ({:?}): {} (policy: {})",
            source_entry.id,
            source_cap,
            unsupported_capabilities.join(", "),
            criteria.status_rules.unimplemented_claimed_capability
        ));
    }
    if criteria.technical_gates.require_original_sha256_unchanged {
        if let Some(ref p) = orig_file_path {
            let after_sha = digest::sha256(&std::fs::read(p)?);
            if after_sha != orig_sha_before {
                tech_failures
                    .push("Original file SHA-256 changed during analysis/render".to_string());
            }
        }
    }
    if criteria.technical_gates.require_deterministic_repeat_render && dry_a != dry_b {
        tech_failures
            .push("Repeated source-free dry renders were not sample-identical".to_string());
    }
    if criteria.technical_gates.require_all_samples_finite && dry_a.iter().any(|s| !s.is_finite()) {
        tech_failures.push("Dry output contains NaN or Inf sample".to_string());
    }
    let peak = dry_a
        .iter()
        .fold(0.0_f64, |acc, &s| acc.max(f64::from(s).abs()));
    if peak > criteria.technical_gates.max_abs_sample_headroom + 1e-6 {
        tech_failures.push(format!(
            "Dry peak {:.4} exceeds declared headroom {:.4}",
            peak, criteria.technical_gates.max_abs_sample_headroom
        ));
    }
    if criteria
        .technical_gates
        .require_exact_frame_count_preservation
        && dry_a.len() != samples.len()
    {
        tech_failures.push(format!(
            "Dry frame count {} != input frame count {}",
            dry_a.len(),
            samples.len()
        ));
    }
    let is_silence_case = case.case_id.contains("silence");
    let dry_rms = if dry_a.is_empty() {
        0.0
    } else {
        (dry_a
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / dry_a.len() as f64)
            .sqrt()
    };
    if !is_silence_case && dry_rms < criteria.technical_gates.min_non_silent_rms {
        tech_failures.push(format!(
            "Dry RMS {:.6} below non-silent minimum {:.6}",
            dry_rms, criteria.technical_gates.min_non_silent_rms
        ));
    }

    // Stage 2–5 bypass identity check (both Stage 2 zero-strength edit and Stages 3–5 bypass)
    if criteria.technical_gates.require_stage2_to_5_identity_bypass {
        let clip_dur_s = dry_a.len() as f64 / f64::from(rate);
        if clip_dur_s >= 0.05 {
            let zero_edit = DryRegionEdit {
                id: "qual-stage2-bypass".to_string(),
                kind: "range".to_string(),
                start_s: 0.0,
                end_s: clip_dur_s.min(0.25),
                min_hz: None,
                max_hz: None,
                note: String::new(),
                action: RegionFixAction::Smooth,
                strength: 0.0,
                crossfade_ms: 12.0,
                pass_step: 1,
                target_partial_index: None,
            };
            match region_edit::apply_dry_region_edit(
                &dry_a,
                &cues_reloaded,
                source_entry,
                &voicing,
                &zero_edit,
            ) {
                Ok(edit_out) => {
                    if edit_out.edited_dry != dry_a || !edit_out.outside_bit_identical {
                        tech_failures.push(
                            "Bypassed Stage 2 zero-strength region edit did not return bit-identical dry output"
                                .to_string(),
                        );
                    }
                }
                Err(err) => {
                    tech_failures.push(format!(
                        "Bypassed Stage 2 zero-strength region edit failed: {err}"
                    ));
                }
            }
        }
        let mut cfg = PostDryPipelineConfig::default();
        cfg.rig.source_index = source_idx;
        cfg.mic_enabled = false;
        cfg.room_enabled = false;
        cfg.plugin_slot.enabled = false;
        let post = pipeline::run_post_dry_pipeline(&dry_a, rate, &cfg, sources, mics, surfaces);
        if post.samples != dry_a {
            tech_failures
                .push("Bypassed Stages 3-5 did not return bit-identical dry output".to_string());
        }
    }

    // Save retained case artifacts (cue packet + dry WAV)
    let case_dir = out_dir.join(&case.case_id);
    std::fs::create_dir_all(&case_dir)?;
    std::fs::write(case_dir.join("cues.json"), &cues_json)?;
    let dry_wav_path = case_dir.join("dry_candidate.wav");
    if dry_wav_path.exists() {
        let _ = std::fs::remove_file(&dry_wav_path);
    }
    write_wav(rate, &dry_a, &dry_wav_path)?;
    let dry_sha = f32_slice_sha256(&dry_a);

    // Musical scoring (independent measurement on rendered `dry_a` audio)
    let pitched_expected: Vec<&ExpectedEvent> = case
        .expected_events
        .iter()
        .filter(|e| e.kind == "pitched")
        .collect();
    let unpitched_expected: Vec<&ExpectedEvent> = case
        .expected_events
        .iter()
        .filter(|e| e.kind == "unpitched")
        .collect();

    let audio_pitch_frames =
        compute_audio_pitch_frames_for_scorer(&dry_a, rate, source_cap, scorer_version);
    let (
        multi_pitch_report,
        pitch_coverage_report,
        contour_report,
        resonance_report,
        mismatch_table_path,
    ) = if scorer_version.includes_v2_diagnostics() {
        let multi_frames = estimate_multi_pitch_frames(&dry_a, rate, source_cap);
        let (mp_rep, mismatch_tbl) = evaluate_multi_pitch_and_mismatch_table(
            &case.case_id,
            scorer_version,
            &pitched_expected,
            &audio_pitch_frames,
            &multi_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let cov_rep =
            if source_cap != reperform::SourceAnalysisCapability::UnpitchedPercussionTransient {
                Some(evaluate_pitch_coverage(&samples, &dry_a, rate, source_cap))
            } else {
                None
            };
        let cont_rep = if !is_silence_case
            && source_cap != reperform::SourceAnalysisCapability::UnpitchedPercussionTransient
        {
            Some(evaluate_reference_vs_dry_contour(
                &samples, &dry_a, rate, source_cap,
            ))
        } else {
            None
        };
        let res_rep = evaluate_resonance_vs_false_excitation(
            &pitched_expected,
            &samples,
            &dry_a,
            rate,
            source_cap,
            &audio_pitch_frames,
            &multi_frames,
        );

        let mismatch_json_path = case_dir.join("mismatch-table.json");
        let mismatch_tsv_path = case_dir.join("mismatch-table.tsv");
        let mut tbl_json = serde_json::to_string_pretty(&mismatch_tbl)?;
        tbl_json.push('\n');
        std::fs::write(&mismatch_json_path, tbl_json)?;
        std::fs::write(&mismatch_tsv_path, format_mismatch_table_tsv(&mismatch_tbl))?;

        let diag_bundle = serde_json::json!({
            "case_id": case.case_id,
            "scorer_version": scorer_version.version_id(),
            "multi_pitch": mp_rep,
            "pitch_coverage": cov_rep,
            "contour": cont_rep,
            "resonance_vs_excitation": res_rep,
        });
        let mut diag_json = serde_json::to_string_pretty(&diag_bundle)?;
        diag_json.push('\n');
        std::fs::write(case_dir.join("contour-and-resonance.json"), diag_json)?;

        (
            Some(mp_rep),
            cov_rep,
            cont_rep,
            Some(res_rep),
            Some(mismatch_json_path.display().to_string()),
        )
    } else {
        (None, None, None, None, None)
    };

    let mut pitched_precision = None;
    let mut pitched_recall = None;
    let mut pitched_offset_precision = None;
    let mut pitched_offset_recall = None;
    let mut continuous_pitch_frame_accuracy = None;
    let mut continuous_pitch_octave_error_rate = None;
    let mut unpitched_precision = None;
    let mut unpitched_recall = None;
    let mut false_voicing_unvoiced_rate = None;
    let mut false_voicing_silent_rate = None;

    let mut musical_failures = Vec::new();
    let mut evaluated_any_musical_target = false;

    if criteria.musical_targets.pitched_notes.allow_octave_folding {
        musical_failures.push(
            "Prohibited scorer transform enabled: allow_octave_folding must be false".to_string(),
        );
    }

    if is_silence_case {
        evaluated_any_musical_target = true;
        let total_frames = cues.frame_evidence.len().max(1);
        let voiced_cue_frames = cues
            .frame_evidence
            .iter()
            .filter(|f| f.status == EvidenceStatus::Supported && f.selected_hz.is_some())
            .count();
        let cue_fv_rate = voiced_cue_frames as f64 / total_frames as f64;
        let audio_fv_rate = if audio_pitch_frames.is_empty() {
            0.0
        } else {
            audio_pitch_frames
                .iter()
                .filter(|(_, f0)| f0.is_some())
                .count() as f64
                / audio_pitch_frames.len() as f64
        };
        let fv_rate = cue_fv_rate.max(audio_fv_rate);
        false_voicing_silent_rate = Some(fv_rate);
        if fv_rate
            > criteria
                .musical_targets
                .false_voicing
                .max_false_voicing_silent_rate
            || !cues.notes.is_empty()
            || dry_rms > 1e-6
        {
            musical_failures.push(format!(
                "True-silence control produced false voicing rate {:.4} (cue={:.4}, audio={:.4}), notes={}, dry_rms={:.6}",
                fv_rate,
                cue_fv_rate,
                audio_fv_rate,
                cues.notes.len(),
                dry_rms
            ));
        }
    } else {
        if !pitched_expected.is_empty() {
            evaluated_any_musical_target = true;
            let (p, r, op, or) = score_pitched_events_from_audio(
                &pitched_expected,
                &audio_pitch_frames,
                &criteria.musical_targets.pitched_notes,
            );
            pitched_precision = Some(p);
            pitched_recall = Some(r);
            pitched_offset_precision = Some(op);
            pitched_offset_recall = Some(or);
            if p < criteria.musical_targets.pitched_notes.min_precision
                || r < criteria.musical_targets.pitched_notes.min_recall
            {
                musical_failures.push(format!(
                    "Pitched note onset score below target (precision={:.3}, recall={:.3}; required >= {:.2}/{:.2})",
                    p,
                    r,
                    criteria.musical_targets.pitched_notes.min_precision,
                    criteria.musical_targets.pitched_notes.min_recall
                ));
            }
            if op < criteria.musical_targets.pitched_notes.min_precision
                || or < criteria.musical_targets.pitched_notes.min_recall
            {
                musical_failures.push(format!(
                    "Pitched note offset score below target (offset_precision={:.3}, offset_recall={:.3}; required >= {:.2}/{:.2})",
                    op,
                    or,
                    criteria.musical_targets.pitched_notes.min_precision,
                    criteria.musical_targets.pitched_notes.min_recall
                ));
            }
            if let Some((frame_acc, octave_err)) = score_continuous_voiced_pitch(
                &pitched_expected,
                &audio_pitch_frames,
                &criteria.musical_targets.continuous_voiced_pitch,
            ) {
                continuous_pitch_frame_accuracy = Some(frame_acc);
                continuous_pitch_octave_error_rate = Some(octave_err);
                if frame_acc
                    < criteria
                        .musical_targets
                        .continuous_voiced_pitch
                        .min_frame_accuracy_within_cents
                {
                    musical_failures.push(format!(
                        "Continuous voiced-pitch frame accuracy {:.3} below target {:.2}",
                        frame_acc,
                        criteria
                            .musical_targets
                            .continuous_voiced_pitch
                            .min_frame_accuracy_within_cents
                    ));
                }
                if octave_err
                    > criteria
                        .musical_targets
                        .continuous_voiced_pitch
                        .max_raw_octave_error_rate
                {
                    musical_failures.push(format!(
                        "Raw octave error rate {:.3} exceeds maximum {:.2}",
                        octave_err,
                        criteria
                            .musical_targets
                            .continuous_voiced_pitch
                            .max_raw_octave_error_rate
                    ));
                }
            }
        }

        if !unpitched_expected.is_empty() {
            evaluated_any_musical_target = true;
            let (p, r) = score_unpitched_events(
                &unpitched_expected,
                &dry_a,
                rate,
                &criteria.musical_targets.unpitched_hits,
            );
            unpitched_precision = Some(p);
            unpitched_recall = Some(r);
            if p < criteria.musical_targets.unpitched_hits.min_precision
                || r < criteria.musical_targets.unpitched_hits.min_recall
            {
                musical_failures.push(format!(
                    "Unpitched hit score below target (precision={:.3}, recall={:.3}; required >= {:.2})",
                    p, r, criteria.musical_targets.unpitched_hits.min_precision
                ));
            }
        }

        if evaluated_any_musical_target {
            if let Some(unvoiced_fv) =
                score_unvoiced_false_voicing_rate(&pitched_expected, &audio_pitch_frames)
            {
                false_voicing_unvoiced_rate = Some(unvoiced_fv);
                if unvoiced_fv
                    > criteria
                        .musical_targets
                        .false_voicing
                        .max_false_voicing_unvoiced_rate
                {
                    musical_failures.push(format!(
                        "False voicing rate on unvoiced/silent intervals {:.4} exceeds maximum {:.4}",
                        unvoiced_fv,
                        criteria
                            .musical_targets
                            .false_voicing
                            .max_false_voicing_unvoiced_rate
                    ));
                }
            }
        }
    }

    let musical_status = if !evaluated_any_musical_target {
        "NOT RUN"
    } else if musical_failures.is_empty() {
        "PASS"
    } else {
        "FAIL"
    };

    let executed_application_surfaces = vec!["cli".to_string()];
    let unverified_application_surfaces: Vec<String> = case
        .required_application_surfaces
        .iter()
        .filter(|s| s.as_str() != "cli")
        .cloned()
        .collect();

    let technical_status = if tech_failures.is_empty() {
        "PASS"
    } else {
        "FAIL"
    };
    let overall = if technical_status == "FAIL" || musical_status == "FAIL" {
        "FAIL"
    } else if musical_status == "NOT RUN" || !unverified_application_surfaces.is_empty() {
        "NOT RUN"
    } else {
        "PASS"
    };

    let mut detail_parts = Vec::new();
    detail_parts.extend(tech_failures);
    detail_parts.extend(musical_failures);
    if !unverified_application_surfaces.is_empty() {
        detail_parts.push(format!(
            "Required application surface(s) not executed in CLI run: {}",
            unverified_application_surfaces.join(", ")
        ));
    }
    let detail = if detail_parts.is_empty() {
        format!(
            "Technical gates passed; musical status {}; human listening remains NOT RUN.",
            musical_status
        )
    } else {
        detail_parts.join("; ")
    };

    let application_surface_status = if unverified_application_surfaces.is_empty() {
        "PASS"
    } else {
        "PARTIAL"
    };

    Ok(CaseQualificationResult {
        case_id: case.case_id.clone(),
        source_catalog_id: case.source_catalog_id.clone(),
        display_family: case.display_family.clone(),
        provenance_class: case.provenance_class.clone(),
        partition: case.partition.clone(),
        analyzer_used: analyzer_used_label.to_string(),
        renderer_model_id: source_entry.regen_model.model_id.to_string(),
        asset_provenance_status: "PASS".to_string(),
        technical_status: technical_status.to_string(),
        musical_status: musical_status.to_string(),
        application_surface_status: application_surface_status.to_string(),
        human_review_status: "NOT RUN".to_string(),
        overall_automated_status: overall.to_string(),
        detail,
        sample_rate: Some(rate),
        frame_count: Some(samples.len()),
        original_sha256: Some(orig_sha_before),
        cue_packet_sha256: Some(cue_sha),
        dry_output_sha256: Some(dry_sha),
        pitched_precision,
        pitched_recall,
        pitched_offset_precision,
        pitched_offset_recall,
        continuous_pitch_frame_accuracy,
        continuous_pitch_octave_error_rate,
        unpitched_precision,
        unpitched_recall,
        false_voicing_unvoiced_rate,
        false_voicing_silent_rate,
        multi_pitch: multi_pitch_report,
        pitch_coverage: pitch_coverage_report,
        contour: contour_report,
        resonance_vs_excitation: resonance_report,
        mismatch_table_path,
        executed_application_surfaces,
        unverified_application_surfaces,
        artifacts_dir: Some(case_dir.display().to_string()),
    })
}

fn blocked_case_result(
    case: &FixtureCase,
    source_entry: &SourceEntry,
    reason: String,
) -> CaseQualificationResult {
    let unverified: Vec<String> = case
        .required_application_surfaces
        .iter()
        .filter(|s| s.as_str() != "cli")
        .cloned()
        .collect();
    CaseQualificationResult {
        case_id: case.case_id.clone(),
        source_catalog_id: case.source_catalog_id.clone(),
        display_family: case.display_family.clone(),
        provenance_class: case.provenance_class.clone(),
        partition: case.partition.clone(),
        analyzer_used: "not_executed".to_string(),
        renderer_model_id: source_entry.regen_model.model_id.to_string(),
        asset_provenance_status: "BLOCKED".to_string(),
        technical_status: "BLOCKED".to_string(),
        musical_status: "BLOCKED".to_string(),
        application_surface_status: "NOT RUN".to_string(),
        human_review_status: "NOT RUN".to_string(),
        overall_automated_status: "BLOCKED".to_string(),
        detail: reason,
        sample_rate: None,
        frame_count: None,
        original_sha256: None,
        cue_packet_sha256: None,
        dry_output_sha256: None,
        pitched_precision: None,
        pitched_recall: None,
        pitched_offset_precision: None,
        pitched_offset_recall: None,
        continuous_pitch_frame_accuracy: None,
        continuous_pitch_octave_error_rate: None,
        unpitched_precision: None,
        unpitched_recall: None,
        false_voicing_unvoiced_rate: None,
        false_voicing_silent_rate: None,
        multi_pitch: None,
        pitch_coverage: None,
        contour: None,
        resonance_vs_excitation: None,
        mismatch_table_path: None,
        executed_application_surfaces: vec!["cli".to_string()],
        unverified_application_surfaces: unverified,
        artifacts_dir: None,
    }
}

/// Evaluate rendered audio buffers under an explicit [`ScorerVersion`] so `checkpoint5` (`GuitarPitched`
/// prototype routing on non-guitar families), `checkpoint6`, and `checkpoint7` audio can be compared
/// under **identical independent scorer versions** before attributing score deltas to reconstruction.
pub fn score_rendered_audio_under_identical_scorers(
    case: &FixtureCase,
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
    criteria: &QualificationCriteria,
) -> serde_json::Value {
    let pitched_expected: Vec<&ExpectedEvent> = case
        .expected_events
        .iter()
        .filter(|e| e.kind == "pitched")
        .collect();

    let eval_mono_from_frames =
        |ver: ScorerVersion, frames: &[(f64, Option<f64>)]| -> serde_json::Value {
            if pitched_expected.is_empty() {
                let fv_unvoiced = score_unvoiced_false_voicing_rate(&[], frames);
                return serde_json::json!({
                    "scorer_version": ver.version_id(),
                    "pitched_precision": null,
                    "pitched_recall": null,
                    "pitched_offset_precision": null,
                    "pitched_offset_recall": null,
                    "continuous_pitch_frame_accuracy": null,
                    "continuous_pitch_octave_error_rate": null,
                    "false_voicing_unvoiced_rate": fv_unvoiced,
                });
            }
            let (p, r, op, or) = score_pitched_events_from_audio(
                &pitched_expected,
                frames,
                &criteria.musical_targets.pitched_notes,
            );
            let cont = score_continuous_voiced_pitch(
                &pitched_expected,
                frames,
                &criteria.musical_targets.continuous_voiced_pitch,
            );
            let fv = score_unvoiced_false_voicing_rate(&pitched_expected, frames);
            serde_json::json!({
                "scorer_version": ver.version_id(),
                "pitched_precision": p,
                "pitched_recall": r,
                "pitched_offset_precision": op,
                "pitched_offset_recall": or,
                "continuous_pitch_frame_accuracy": cont.map(|x| x.0),
                "continuous_pitch_octave_error_rate": cont.map(|x| x.1),
                "false_voicing_unvoiced_rate": fv,
            })
        };

    let v1_0_frames = compute_audio_pitch_frames_for_scorer(
        dry,
        rate,
        source_cap,
        ScorerVersion::V1_0Checkpoint5Mono,
    );
    let v1_1_frames = compute_audio_pitch_frames_for_scorer(
        dry,
        rate,
        source_cap,
        ScorerVersion::V1_1Checkpoint6Mono,
    );
    let v1_0 = eval_mono_from_frames(ScorerVersion::V1_0Checkpoint5Mono, &v1_0_frames);
    let v1_1 = eval_mono_from_frames(ScorerVersion::V1_1Checkpoint6Mono, &v1_1_frames);
    let mp_frames = estimate_multi_pitch_frames(dry, rate, source_cap);
    let (mp_rep, _) = evaluate_multi_pitch_and_mismatch_table(
        &case.case_id,
        ScorerVersion::V2_1PitchCoverage,
        &pitched_expected,
        &v1_1_frames,
        &mp_frames,
        &criteria.musical_targets.pitched_notes,
    );
    let pitch_coverage = evaluate_pitch_coverage(reference, dry, rate, source_cap);
    let contour = evaluate_reference_vs_dry_contour(reference, dry, rate, source_cap);
    let resonance = evaluate_resonance_vs_false_excitation(
        &pitched_expected,
        reference,
        dry,
        rate,
        source_cap,
        &v1_1_frames,
        &mp_frames,
    );

    serde_json::json!({
        "dry_output_sha256": f32_slice_sha256(dry),
        "scorer_v1_0_checkpoint5_mono": v1_0,
        "scorer_v1_1_checkpoint6_mono": v1_1,
        "scorer_v2_0_multipitch_contour": {
            "scorer_version": ScorerVersion::V2_0MultiPitchAndContour.version_id(),
            "multi_pitch": mp_rep.clone(),
            "contour": contour.clone(),
            "resonance_vs_excitation": resonance.clone(),
        },
        "scorer_v2_1_pitch_coverage": {
            "scorer_version": ScorerVersion::V2_1PitchCoverage.version_id(),
            "multi_pitch": mp_rep,
            "pitch_coverage": pitch_coverage,
            "contour": contour,
            "resonance_vs_excitation": resonance,
        }
    })
}

/// Separate In-Process Routing Diagnostic (`verified_historical_audio_reproduction = false`):
/// Compares routing through legacy `analyze_guitar` vs `analyze_for_source` using the CURRENT
/// renderer. Per Priority 2, this MUST NOT be labeled as verified historical audio reproduction;
/// use [`evaluate_verified_historical_artifact_dirs`] on retained WAVs or independently compiled
/// historical source revisions (`checkpoint5`, `checkpoint6`, `checkpoint7`) for true historical attribution.
pub fn run_identical_scorer_baseline_attribution(
    manifest_path: &Path,
    criteria_path: &Path,
    out_json_path: &Path,
) -> Result<serde_json::Value> {
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let criteria_bytes = std::fs::read(criteria_path)?;
    let criteria_sha = digest::sha256(&criteria_bytes);
    let criteria: QualificationCriteria = serde_json::from_slice(&criteria_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let voicing = VoicingControls::default();

    let mut rows = Vec::new();
    for case in &manifest.cases {
        if case.provenance_class != "real_recording" {
            continue;
        }
        let Some((_, source_entry)) = find_catalog_source(&sources, &case.source_catalog_id) else {
            continue;
        };
        let Some(wav_path) = resolve_local_wav_path(case) else {
            rows.push(serde_json::json!({
                "case_id": case.case_id,
                "status": "BLOCKED_MISSING_LOCAL_WAV"
            }));
            continue;
        };
        if !wav_path.exists() {
            rows.push(serde_json::json!({
                "case_id": case.case_id,
                "status": "BLOCKED_MISSING_LOCAL_WAV"
            }));
            continue;
        };
        let (spec, samples) = qa::read_audio(&wav_path)?;
        if spec.channels != 1 {
            continue;
        }
        let rate = spec.sample_rate;
        let source_cap = reperform::source_analysis_capability(source_entry);

        // Separate routing diagnostic ONLY (synthesized through CURRENT renderer, NOT historical binary):
        let (legacy_route_cues, legacy_route_analyzer) = match source_cap {
            reperform::SourceAnalysisCapability::SoloVoice => (
                crate::voice_model::analyze_solo_voice_performance(&samples, rate)?,
                "voice_model::analyze_solo_voice_performance (current binary routing diagnostic)",
            ),
            reperform::SourceAnalysisCapability::LowRegisterBassPitched => (
                reperform::analyze_low_register_bass(&samples, rate)?,
                "reperform::analyze_low_register_bass (current binary routing diagnostic)",
            ),
            _ => (
                reperform::analyze_guitar(&samples, rate)?,
                "reperform::analyze_guitar (prototype routing through current renderer — diagnostic only)",
            ),
        };
        let legacy_cues_json = serde_json::to_string_pretty(&legacy_route_cues)?;
        let legacy_cue_sha = digest::sha256(legacy_cues_json.as_bytes());
        let legacy_dry = legacy_route_cues.synthesize_dry_with_instructions(
            source_entry,
            &voicing,
            None,
            None,
        )?;

        let (cur_cues, cur_analyzer) = reperform::analyze_for_source(&samples, rate, source_entry)?;
        let cur_cues_json = serde_json::to_string_pretty(&cur_cues)?;
        let cur_cue_sha = digest::sha256(cur_cues_json.as_bytes());
        let cur_dry = if cur_cue_sha == legacy_cue_sha {
            legacy_dry.clone()
        } else {
            cur_cues.synthesize_dry_with_instructions(source_entry, &voicing, None, None)?
        };

        let audio_identical = legacy_dry == cur_dry;
        let legacy_eval = score_rendered_audio_under_identical_scorers(
            case,
            &samples,
            &legacy_dry,
            rate,
            source_cap,
            &criteria,
        );
        let cur_eval = if audio_identical {
            legacy_eval.clone()
        } else {
            score_rendered_audio_under_identical_scorers(
                case, &samples, &cur_dry, rate, source_cap, &criteria,
            )
        };

        rows.push(serde_json::json!({
            "case_id": case.case_id,
            "partition": case.partition,
            "display_family": case.display_family,
            "source_capability": source_cap.id_str(),
            "verified_historical_audio_reproduction": false,
            "audio_bit_identical_between_legacy_route_and_current": audio_identical,
            "legacy_routing_through_current_renderer_diagnostic": {
                "analyzer_used": legacy_route_analyzer,
                "cue_packet_sha256": legacy_cue_sha,
                "scores_by_identical_scorer": legacy_eval,
            },
            "current_audio": {
                "analyzer_used": cur_analyzer,
                "cue_packet_sha256": cur_cue_sha,
                "scores_by_identical_scorer": cur_eval,
            }
        }));
    }

    let doc = serde_json::json!({
        "schema_version": "1.1.0",
        "mode": "routing_diagnostic_through_current_renderer",
        "verified_historical_audio_reproduction": false,
        "criteria_sha256": criteria_sha,
        "purpose": "Separate routing diagnostic: compares prototype guitar-routing vs capability-aware routing through the CURRENT renderer. Not a historical binary audio reproduction; see evaluate_verified_historical_artifact_dirs for independently compiled historical revisions.",
        "real_recording_cases": rows,
    });
    if let Some(parent) = out_json_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&doc)?;
    text.push('\n');
    crate::report_export::atomic_write_bytes(out_json_path, text.as_bytes())?;
    Ok(doc)
}

/// Priority 2 Verified Historical Baseline Attribution:
/// Evaluates genuine historical `dry_candidate.wav` and `cues.json` artifacts retained in evidence
/// archives or produced by independently compiled historical source revisions (`checkpoint5`,
/// `checkpoint6`, `checkpoint7`, etc.) under **identical independent scorer versions** (`v1.0.0`,
/// `v1.1.0`, `v2.0.0`, and `v2.1.0`), verifying `cue_packet_sha256`, `dry_wav_file_sha256`, and
/// `dry_output_sha256` without routing historical cues through the current renderer.
pub fn evaluate_verified_historical_artifact_dirs(
    manifest_path: &Path,
    criteria_path: &Path,
    labeled_dirs: &[(String, PathBuf)],
    out_json_path: &Path,
) -> Result<serde_json::Value> {
    if labeled_dirs.is_empty() {
        return Err("At least one labeled historical cases directory is required".into());
    }
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let criteria_bytes = std::fs::read(criteria_path)?;
    let criteria_sha = digest::sha256(&criteria_bytes);
    let criteria: QualificationCriteria = serde_json::from_slice(&criteria_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();

    let mut rows = Vec::new();
    for case in &manifest.cases {
        if case.provenance_class != "real_recording" {
            continue;
        }
        let Some((_, source_entry)) = find_catalog_source(&sources, &case.source_catalog_id) else {
            continue;
        };
        let Some(wav_path) = resolve_local_wav_path(case) else {
            return Err(format!(
                "Missing local reference WAV for real recording '{}'; historical verification requires verified reference audio.",
                case.case_id
            )
            .into());
        };
        let raw_orig = std::fs::read(&wav_path)?;
        let orig_sha = digest::sha256(&raw_orig);
        if let Some(exp) = &case.expected_wav_sha256 {
            if !exp.eq_ignore_ascii_case(&orig_sha) {
                return Err(format!(
                    "Reference WAV SHA-256 mismatch on '{}': expected {}, got {}",
                    case.case_id, exp, orig_sha
                )
                .into());
            }
        }
        let (ref_spec, ref_samples) = qa::read_audio(&wav_path)?;
        if ref_spec.channels != 1 {
            return Err(format!("Expected 1-channel reference WAV for '{}'", case.case_id).into());
        }
        let rate = ref_spec.sample_rate;
        let source_cap = reperform::source_analysis_capability(source_entry);

        let mut rev_entries = serde_json::Map::new();
        for (label, cases_root) in labeled_dirs {
            let case_dir = cases_root.join(&case.case_id);
            let cues_path = case_dir.join("cues.json");
            let dry_wav_path = case_dir.join("dry_candidate.wav");
            if !cues_path.is_file() || !dry_wav_path.is_file() {
                return Err(format!(
                    "Missing historical artifact for revision '{label}' case '{}' at '{}'",
                    case.case_id,
                    case_dir.display()
                )
                .into());
            }
            let cues_bytes = std::fs::read(&cues_path)?;
            let cue_sha = digest::sha256(&cues_bytes);
            let wav_file_bytes = std::fs::read(&dry_wav_path)?;
            let wav_file_sha = digest::sha256(&wav_file_bytes);
            let (dry_spec, dry_samples) = qa::read_audio(&dry_wav_path)?;
            if dry_spec.channels != 1 || dry_spec.sample_rate != rate {
                return Err(format!(
                    "Historical dry WAV spec mismatch for '{label}' case '{}': {} ch @ {} Hz (expected 1 ch @ {} Hz)",
                    case.case_id, dry_spec.channels, dry_spec.sample_rate, rate
                )
                .into());
            }
            let dry_pcm_sha = f32_slice_sha256(&dry_samples);
            let scores = score_rendered_audio_under_identical_scorers(
                case,
                &ref_samples,
                &dry_samples,
                rate,
                source_cap,
                &criteria,
            );
            rev_entries.insert(
                label.clone(),
                serde_json::json!({
                    "case_dir": case_dir.display().to_string(),
                    "cue_packet_sha256": cue_sha,
                    "dry_wav_file_sha256": wav_file_sha,
                    "dry_output_sha256": dry_pcm_sha,
                    "frame_count": dry_samples.len(),
                    "scores_by_identical_scorer": scores,
                }),
            );
        }

        rows.push(serde_json::json!({
            "case_id": case.case_id,
            "partition": case.partition,
            "display_family": case.display_family,
            "source_capability": source_cap.id_str(),
            "verified_original_sha256": orig_sha,
            "revisions": rev_entries,
        }));
    }

    let doc = serde_json::json!({
        "schema_version": "2.1.0",
        "mode": "verified_historical_audio_reproduction",
        "verified_historical_audio_reproduction": true,
        "criteria_sha256": criteria_sha,
        "scorer_version_primary": ScorerVersion::V2_1PitchCoverage.version_id(),
        "revisions_compared": labeled_dirs.iter().map(|(l, p)| serde_json::json!({
            "revision_label": l,
            "cases_dir": p.display().to_string(),
        })).collect::<Vec<_>>(),
        "purpose": "Priority 2 & Priority 3 verified historical baseline attribution: evaluates independently compiled or retained historical dry_candidate.wav artifacts across revisions under identical independent scorers (v1.0.0, v1.1.0, v2.0.0, v2.1.0) without routing historical cues through the current renderer.",
        "real_recording_cases": rows,
    });
    if let Some(parent) = out_json_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&doc)?;
    text.push('\n');
    crate::report_export::atomic_write_bytes(out_json_path, text.as_bytes())?;
    Ok(doc)
}

fn collect_files_recursive_sorted(root: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !root.exists() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(root)?.collect::<std::result::Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let p = entry.path();
        let ft = entry.file_type()?;
        if ft.is_dir() {
            collect_files_recursive_sorted(&p, out)?;
        } else if ft.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

/// Priority 1 & 4 Separate Recoverable Qualification Evidence Packager:
/// Runs the full qualification campaign with `ScorerVersion::V2_1PitchCoverage` and preserves
/// all `dry_candidate.wav` files, `cues.json`, per-case `mismatch-table.{json,tsv}`,
/// `contour-and-resonance.json`, copied non-audio publisher `annotations/`, `scorer-identity.json`,
/// `original-recordings-hashes.json`, and a complete `evidence-files.sha256` manifest.
pub fn package_qualification_evidence(
    manifest_path: &Path,
    criteria_path: &Path,
    package_dir: &Path,
) -> Result<serde_json::Value> {
    package_qualification_evidence_with_placement(
        manifest_path,
        criteria_path,
        package_dir,
        reperform::PitchPlacementMode::Off,
    )
}

pub fn package_qualification_evidence_with_placement(
    manifest_path: &Path,
    criteria_path: &Path,
    package_dir: &Path,
    pitch_placement_mode: reperform::PitchPlacementMode,
) -> Result<serde_json::Value> {
    std::fs::create_dir_all(package_dir)?;
    let cases_dir = package_dir.join("cases");
    std::fs::create_dir_all(&cases_dir)?;

    let report = run_qualification_campaign_with_options(
        manifest_path,
        criteria_path,
        &cases_dir,
        None,
        ScorerVersion::V2_1PitchCoverage,
        pitch_placement_mode,
    )?;

    // Copy qualification report + scorer identity to top level of evidence package
    let mut report_text = serde_json::to_string_pretty(&report)?;
    report_text.push('\n');
    std::fs::write(package_dir.join("qualification-report.json"), &report_text)?;

    let mut scorer_text = serde_json::to_string_pretty(&report.scorer_identity)?;
    scorer_text.push('\n');
    std::fs::write(package_dir.join("scorer-identity.json"), &scorer_text)?;

    // Copy manifest.json, criteria.json, and non-audio annotation/reference files
    let annotations_dir = package_dir.join("annotations");
    std::fs::create_dir_all(&annotations_dir)?;
    std::fs::copy(manifest_path, annotations_dir.join("manifest.json"))?;
    std::fs::copy(criteria_path, annotations_dir.join("criteria.json"))?;
    if let Some(qual_root) = manifest_path.parent() {
        let refs_src = qual_root.join("references");
        if refs_src.is_dir() {
            let refs_dst = annotations_dir.join("references");
            std::fs::create_dir_all(&refs_dst)?;
            let mut ref_files = Vec::new();
            collect_files_recursive_sorted(&refs_src, &mut ref_files)?;
            for rf in ref_files {
                if let Some(fname) = rf.file_name() {
                    std::fs::copy(&rf, refs_dst.join(fname))?;
                }
            }
        }
    }

    // Write `original-recordings-hashes.json` (provenance + verified SHA-256 digests, without redistributing third-party audio)
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let mut recording_hashes = Vec::new();
    for case in &manifest.cases {
        let res = report.cases.iter().find(|r| r.case_id == case.case_id);
        recording_hashes.push(serde_json::json!({
            "case_id": case.case_id,
            "provenance_class": case.provenance_class,
            "partition": case.partition,
            "dataset": case.dataset,
            "source_url": case.source_url,
            "asset_identifier": case.asset_identifier,
            "license": case.license,
            "publisher_checksum": case.publisher_checksum,
            "annotation_reference": case.annotation_reference,
            "annotation_sha256": case.annotation_sha256,
            "upstream_original_sha256": case.upstream_original_sha256,
            "expected_wav_sha256": case.expected_wav_sha256,
            "verified_original_sha256_at_run": res.and_then(|r| r.original_sha256.clone()),
            "cue_packet_sha256": res.and_then(|r| r.cue_packet_sha256.clone()),
            "dry_output_sha256": res.and_then(|r| r.dry_output_sha256.clone()),
            "sample_rate": res.and_then(|r| r.sample_rate),
            "frame_count": res.and_then(|r| r.frame_count),
        }));
    }
    let mut orig_hashes_text = serde_json::to_string_pretty(&serde_json::json!({
        "schema_version": "1.0.0",
        "manifest_version": manifest.manifest_version,
        "scorer_version": report.scorer_identity.scorer_version,
        "pitch_placement_mode": report.scorer_identity.pitch_placement_mode,
        "cases": recording_hashes,
    }))?;
    orig_hashes_text.push('\n');
    std::fs::write(
        package_dir.join("original-recordings-hashes.json"),
        &orig_hashes_text,
    )?;

    // Generate complete deterministic `evidence-files.sha256` over all packaged files
    let sha_manifest_path = package_dir.join("evidence-files.sha256");
    if sha_manifest_path.exists() {
        let _ = std::fs::remove_file(&sha_manifest_path);
    }
    let mut all_files = Vec::new();
    collect_files_recursive_sorted(package_dir, &mut all_files)?;
    let mut sha_lines = Vec::with_capacity(all_files.len());
    for f in &all_files {
        let rel = f
            .strip_prefix(package_dir)
            .unwrap_or(f)
            .to_string_lossy()
            .replace('\\', "/");
        let h = digest::sha256(&std::fs::read(f)?);
        sha_lines.push(format!("{h}  {rel}"));
    }
    sha_lines.sort();
    let mut sha_body = sha_lines.join("\n");
    sha_body.push('\n');
    std::fs::write(&sha_manifest_path, &sha_body)?;

    Ok(serde_json::json!({
        "package_dir": package_dir.display().to_string(),
        "scorer_version": report.scorer_identity.scorer_version,
        "pitch_placement_mode": report.scorer_identity.pitch_placement_mode,
        "total_cases": report.total_cases,
        "pass_count": report.pass_count,
        "fail_count": report.fail_count,
        "blocked_count": report.blocked_count,
        "not_run_count": report.not_run_count,
        "packaged_file_count": sha_lines.len(),
        "evidence_manifest_sha256": digest::sha256(sha_body.as_bytes()),
    }))
}

fn source_symbol_key_str(sym: studio_catalog::SourceSymbol) -> &'static str {
    use studio_catalog::SourceSymbol;
    match sym {
        SourceSymbol::Unknown => "unknown",
        SourceSymbol::Voice => "voice",
        SourceSymbol::Guitar => "guitar",
        SourceSymbol::Amp => "amp",
        SourceSymbol::Bowed => "bowed",
        SourceSymbol::Wind => "wind",
        SourceSymbol::Brass => "brass",
        SourceSymbol::Percussion => "percussion",
        SourceSymbol::Keyboard => "keyboard",
        SourceSymbol::Ensemble => "ensemble",
    }
}

/// Build the 138-source qualification coverage matrix directly from the authoritative Rust
/// `studio_catalog` and `reperform::describe_source_capability` (zero handwritten JS capability copies).
pub fn build_coverage_matrix(manifest_path: &Path) -> Result<serde_json::Value> {
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    if sources.len() != 138 {
        return Err(format!(
            "Expected 138 sources in studio catalog, got {}",
            sources.len()
        )
        .into());
    }

    let mut real_cases_by_id: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut synth_cases_by_id: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();

    for case in &manifest.cases {
        if find_catalog_source(&sources, &case.source_catalog_id).is_none() {
            return Err(format!(
                "manifest.json case '{}' references unknown source_catalog_id '{}'",
                case.case_id, case.source_catalog_id
            )
            .into());
        }
        let bucket = if case.provenance_class == "real_recording" {
            &mut real_cases_by_id
        } else {
            &mut synth_cases_by_id
        };
        bucket
            .entry(case.source_catalog_id.clone())
            .or_default()
            .push(case.case_id.clone());
    }

    let mut families = std::collections::BTreeSet::new();
    let mut regen_kinds = std::collections::BTreeSet::new();
    let mut cap_classes = std::collections::BTreeSet::new();
    let mut rows = Vec::with_capacity(sources.len());

    for (idx, src) in sources.iter().enumerate() {
        families.insert(src.family.clone());
        regen_kinds.insert(src.regen_model.family_kind.id_str().to_string());
        let desc = reperform::describe_source_capability(src);
        cap_classes.insert(desc.capability_id.clone());
        let real_cases = real_cases_by_id.get(&src.id).cloned().unwrap_or_default();
        let synth_cases = synth_cases_by_id.get(&src.id).cloned().unwrap_or_default();
        rows.push(serde_json::json!({
            "catalog_index": idx,
            "catalog_id": src.id,
            "name": src.name,
            "category": src.category.label(),
            "display_family": src.family,
            "symbol": source_symbol_key_str(src.symbol),
            "renderer_model_id": desc.renderer_model_id,
            "renderer_class": desc.renderer_family_kind,
            "analyzer_capability": desc.capability_id,
            "analyzer_label": desc.analyzer_label,
            "analyzer_f0_range_hz": desc.analyzer_f0_range_hz,
            "analyzer_hpf_hz": desc.analyzer_hpf_hz,
            "range_semantics": desc.range_semantics,
            "published_fundamental_range_hz": desc.published_fundamental_range_hz,
            "published_acoustic_bandwidth_hz": desc.published_acoustic_bandwidth_hz,
            "harmonic_synthesis_ceiling_hz": desc.harmonic_synthesis_ceiling_hz,
            "supports_note_repick": desc.supports_note_repick,
            "scope_status": desc.scope_status,
            "claimed_behavior": desc.claimed_behavior,
            "real_recording_cases": real_cases,
            "synthetic_control_cases": synth_cases,
            "automated_technical_status": "NOT RUN",
            "automated_musical_status": "NOT RUN",
            "synthetic_control_status": "NOT RUN",
            "real_recording_acceptance": "NOT RUN",
            "human_review_status": "NOT RUN",
            "application_surfaces": {
                "cli": "NOT RUN",
                "desktop_gpui": "NOT RUN",
                "tauri_packaged": "NOT RUN"
            },
            "limitations": desc.limitations,
        }));
    }

    Ok(serde_json::json!({
        "schema_version": "1.0.0",
        "generated_from": "spectracraft-mono/capture-reference/source-profiles-138.json + spectracraft_mono::reperform::describe_source_capability",
        "baseline_commit": manifest.baseline_commit,
        "source_count": rows.len(),
        "display_family_count": families.len(),
        "renderer_class_count": regen_kinds.len(),
        "capability_class_count": cap_classes.len(),
        "policy": "Catalog presence, renderer availability, synthetic-control success, real-recording acceptance, application-surface checks, and human listening review are tracked as strictly separate fields. No row is marked recording-qualified without real-recording evidence, passing technical/musical gates, and explicit human review.",
        "rows": rows,
    }))
}

/// Write `coverage-matrix.json` atomically via `report_export::atomic_write_bytes` from Rust.
pub fn generate_coverage_matrix_file(
    manifest_path: &Path,
    out_path: &Path,
) -> Result<serde_json::Value> {
    let matrix = build_coverage_matrix(manifest_path)?;
    let mut text = serde_json::to_string_pretty(&matrix)?;
    text.push('\n');
    crate::report_export::atomic_write_bytes(out_path, text.as_bytes())?;
    Ok(serde_json::json!({
        "out_path": out_path.display().to_string(),
        "source_count": matrix["source_count"],
        "display_family_count": matrix["display_family_count"],
        "renderer_class_count": matrix["renderer_class_count"],
        "capability_class_count": matrix["capability_class_count"],
        "sha256": digest::sha256(text.as_bytes()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_real_recording_blocks_without_synthetic_fallback() {
        let dir =
            std::env::temp_dir().join(format!("spectracraft-qual-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        std::env::remove_var("SPECTRACRAFT_MONNIAUX_WAV");
        let report = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("real_monniaux_slow_solo_20110108"),
        )
        .expect("campaign run");
        assert_eq!(report.cases.len(), 1);
        assert_eq!(report.cases[0].overall_automated_status, "BLOCKED");
        assert_eq!(report.cases[0].human_review_status, "NOT RUN");
        assert!(!report.all_required_automated_passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn synthetic_guitar_and_silence_controls_pass_technical_gates() {
        let dir =
            std::env::temp_dir().join(format!("spectracraft-qual-ctrl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let guitar = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("ctrl_guitar_plucked_arpeggio"),
        )
        .expect("guitar control");
        assert_eq!(guitar.cases[0].technical_status, "PASS");
        assert_eq!(guitar.cases[0].human_review_status, "NOT RUN");

        let silence = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("ctrl_true_silence"),
        )
        .expect("silence control");
        assert_eq!(silence.cases[0].overall_automated_status, "PASS");
        assert_eq!(silence.cases[0].false_voicing_silent_rate, Some(0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn coverage_matrix_matches_138_source_catalog_ids() {
        let matrix_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("coverage-matrix.json");
        let val: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(matrix_path).expect("read matrix"))
                .expect("parse matrix");
        let rows = val["rows"].as_array().expect("rows array");
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        assert_eq!(rows.len(), sources.len());
        for (row, src) in rows.iter().zip(sources.iter()) {
            assert_eq!(row["catalog_id"].as_str(), Some(src.id.as_str()));
            assert_eq!(row["human_review_status"].as_str(), Some("NOT RUN"));
        }
    }

    #[test]
    fn r09_all_manifest_catalog_ids_resolve_in_source_catalog() {
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let manifest: QualificationManifest =
            serde_json::from_str(&std::fs::read_to_string(manifest_path).expect("read manifest"))
                .expect("parse manifest");
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        for case in &manifest.cases {
            assert!(
                find_catalog_source(&sources, &case.source_catalog_id).is_some(),
                "Manifest case '{}' references missing catalog ID '{}'",
                case.case_id,
                case.source_catalog_id
            );
        }
    }

    #[test]
    fn r10_corrupted_dry_audio_fails_independent_pitch_scoring() {
        let rate = 48_000_u32;
        let expected = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.15,
                offset_s: 0.65,
                hz: Some(220.0),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.75,
                offset_s: 1.25,
                hz: Some(330.0),
            },
        ];
        let exp_refs: Vec<&ExpectedEvent> = expected.iter().collect();

        // Synthesize audio with an octave error on the second note (660 Hz instead of 330 Hz)
        let mut bad_dry = vec![0.0_f32; rate as usize * 2];
        for (onset, offset, hz) in [(0.15, 0.65, 220.0), (0.75, 1.25, 660.0)] {
            let s = (onset * rate as f64) as usize;
            let e = (offset * rate as f64) as usize;
            for (offset_idx, sample) in bad_dry[s..e].iter_mut().enumerate() {
                let lt = offset_idx as f64 / rate as f64;
                *sample = (0.3 * (TAU * hz * lt).sin()) as f32;
            }
        }
        let frames = compute_audio_pitch_frames(&bad_dry, rate);
        let note_criteria = PitchedNoteCriteria {
            min_precision: 0.95,
            min_recall: 0.95,
            onset_tolerance_ms: 50.0,
            pitch_tolerance_cents: 50.0,
            offset_tolerance_min_ms: 50.0,
            offset_tolerance_duration_fraction: 0.20,
            allow_octave_folding: false,
        };
        let cont_criteria = ContinuousVoicedPitchCriteria {
            min_frame_accuracy_within_cents: 0.95,
            pitch_tolerance_cents: 50.0,
            max_raw_octave_error_rate: 0.01,
            count_unresolved_as_incorrect: true,
        };
        let (prec, rec, _, _) = score_pitched_events_from_audio(&exp_refs, &frames, &note_criteria);
        assert!(
            rec < 0.95 || prec < 0.95,
            "Octave-shifted dry audio must fail pitched event scoring (p={prec}, r={rec})"
        );
        let (acc, oct_err) =
            score_continuous_voiced_pitch(&exp_refs, &frames, &cont_criteria).expect("cont score");
        assert!(acc < 0.6, "Expected low continuous accuracy, got {acc}");
        assert!(
            oct_err > 0.3,
            "Expected high raw octave error rate, got {oct_err}"
        );
    }

    #[test]
    fn f14_stereo_wav_with_expected_channels_2_is_unconditionally_blocked() {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-qual-f14-stereo-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stereo_wav = dir.join("stereo_silence.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        {
            let mut w = hound::WavWriter::create(&stereo_wav, spec).unwrap();
            for _ in 0..(48_000 * 2) {
                w.write_sample(0.0_f32).unwrap();
            }
            w.finalize().unwrap();
        }
        let case = FixtureCase {
            case_id: "f14_stereo_silence_probe".to_string(),
            source_catalog_id:
                "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_"
                    .to_string(),
            display_family: "Electric Guitar".to_string(),
            provenance_class: "real_recording".to_string(),
            partition: "control".to_string(),
            performance_group: "stereo_reject".to_string(),
            required_capabilities: vec!["deterministic_dry_render".to_string()],
            dataset: None,
            source_url: None,
            asset_identifier: None,
            attribution: None,
            license: None,
            performer_identity: None,
            release_identifier: None,
            publisher_checksum: None,
            conversion_lineage: None,
            annotation_reference: None,
            annotation_sha256: None,
            upstream_original_sha256: None,
            local_wav_env_var: None,
            local_wav_path: Some(stereo_wav.display().to_string()),
            expected_wav_sha256: None,
            expected_sample_rate: Some(48_000),
            expected_channels: Some(2),
            expected_frame_count: Some(48_000),
            recording_specific_diagnostic_windows_s: Vec::new(),
            required_application_surfaces: vec!["cli".to_string()],
            expected_events: Vec::new(),
            notes: None,
        };
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let criteria: QualificationCriteria =
            serde_json::from_str(&std::fs::read_to_string(criteria_path).unwrap()).unwrap();
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = mic_catalog();
        let surfaces = surface_catalog();

        let res = evaluate_case(
            &case,
            &criteria,
            &sources,
            &mics,
            &surfaces,
            &dir,
            ScorerVersion::V2_0MultiPitchAndContour,
            reperform::PitchPlacementMode::Off,
        )
        .unwrap();
        assert_eq!(res.asset_provenance_status, "BLOCKED");
        assert_eq!(res.application_surface_status, "NOT RUN");
        assert_eq!(
            res.overall_automated_status, "BLOCKED",
            "stereo input must be blocked even when expected_channels=2, got: {} ({})",
            res.overall_automated_status, res.detail
        );
        assert!(res.detail.contains("1-channel"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expanded_semitone_legato_cello_and_flute_controls_pass_and_simultaneous_chord_is_not_claimed(
    ) {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-qual-expanded-ctrl-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        for case_id in [
            "ctrl_guitar_semitone_legato",
            "ctrl_bowed_cello_sustained",
            "ctrl_woodwind_flute_sustained",
        ] {
            let rep =
                run_qualification_campaign(&manifest_path, &criteria_path, &dir, Some(case_id))
                    .unwrap_or_else(|e| panic!("run {case_id}: {e}"));
            assert_eq!(
                rep.cases[0].overall_automated_status, "PASS",
                "Expected {case_id} PASS, got {}: {}",
                rep.cases[0].overall_automated_status, rep.cases[0].detail
            );
        }

        // Verify monophonic YIN scorer does NOT claim 1.0 recall on simultaneous polyphonic dyads
        let rate = 48_000_u32;
        let mut dyad = vec![0.0_f32; rate as usize * 2];
        let s = (0.20 * f64::from(rate)) as usize;
        let e = (0.90 * f64::from(rate)) as usize;
        for (idx, slot) in dyad[s..e].iter_mut().enumerate() {
            let lt = idx as f64 / f64::from(rate);
            *slot = (0.20 * (TAU * 261.63 * lt).sin() + 0.20 * (TAU * 329.63 * lt).sin()) as f32;
        }
        let expected_dyad = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.90,
                hz: Some(261.63),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.90,
                hz: Some(329.63),
            },
        ];
        let refs: Vec<&ExpectedEvent> = expected_dyad.iter().collect();
        let note_criteria = PitchedNoteCriteria {
            min_precision: 0.95,
            min_recall: 0.95,
            onset_tolerance_ms: 50.0,
            pitch_tolerance_cents: 50.0,
            offset_tolerance_min_ms: 50.0,
            offset_tolerance_duration_fraction: 0.20,
            allow_octave_folding: false,
        };
        let frames = compute_audio_pitch_frames(&dyad, rate);
        let (_, rec, _, _) = score_pitched_events_from_audio(&refs, &frames, &note_criteria);
        assert!(
            rec <= 0.55,
            "Monophonic YIN scorer cannot evaluate simultaneous polyphonic dyads at >=0.95 recall (got {rec})"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_non_guitar_bass_tuba_piccolo_and_vibraphone_controls_pass_qualification() {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-qual-nonguitar-ctrl-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        for case_id in [
            "ctrl_bass_low_register",
            "ctrl_brass_tuba_low_register",
            "ctrl_woodwind_piccolo_high_register",
            "ctrl_percussion_vibraphone_pitched",
        ] {
            let rep =
                run_qualification_campaign(&manifest_path, &criteria_path, &dir, Some(case_id))
                    .unwrap_or_else(|e| panic!("run {case_id}: {e}"));
            assert_eq!(
                rep.cases[0].overall_automated_status, "PASS",
                "Expected {case_id} PASS, got {}: {}",
                rep.cases[0].overall_automated_status, rep.cases[0].detail
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn section6_independent_scorer_audit_without_production_renderer() {
        // Verify frozen criteria.json SHA-256 is untouched (`allow_octave_folding: false`).
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let criteria_bytes = std::fs::read(&criteria_path).expect("read criteria.json");
        assert_eq!(
            digest::sha256(&criteria_bytes),
            "32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96",
            "Frozen criteria.json digest must never be modified or weakened"
        );
        let criteria: QualificationCriteria =
            serde_json::from_slice(&criteria_bytes).expect("parse criteria.json");
        assert!(!criteria.musical_targets.pitched_notes.allow_octave_folding);

        let rate = 48_000_u32;
        let fs = f64::from(rate);

        // 1. Low bass fundamental (E1 = 41.20 Hz) + pre-onset silence guard (0% false voicing)
        let mut bass_sig = vec![0.0_f32; rate as usize * 2];
        let s1 = (0.30 * fs) as usize;
        let e1 = (1.20 * fs) as usize;
        for (i, slot) in bass_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.010).min(1.0) * (-(lt / 0.70)).exp();
            *slot =
                (0.32 * env * ((TAU * 41.20 * lt).sin() + 0.40 * (TAU * 82.40 * lt).sin())) as f32;
        }
        let exp_bass = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(41.20),
        }];
        let exp_bass_refs: Vec<&ExpectedEvent> = exp_bass.iter().collect();
        let bass_frames = compute_audio_pitch_frames_for_capability(
            &bass_sig,
            rate,
            reperform::SourceAnalysisCapability::LowRegisterBassPitched,
        );
        let (bp, br, _, _) = score_pitched_events_from_audio(
            &exp_bass_refs,
            &bass_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let (b_acc, b_oct) = score_continuous_voiced_pitch(
            &exp_bass_refs,
            &bass_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        let b_fv = score_unvoiced_false_voicing_rate(&exp_bass_refs, &bass_frames).unwrap();
        assert_eq!((bp, br), (1.0, 1.0), "low bass 41.20 Hz onset match");
        assert!(
            b_acc >= 0.98 && b_oct == 0.0,
            "low bass acc={b_acc}, oct={b_oct}"
        );
        assert_eq!(
            b_fv, 0.0,
            "pre-onset half-window silence must produce 0 false voicing"
        );

        // 2. Low brass fundamental (D1 = 36.71 Hz)
        let mut tuba_sig = vec![0.0_f32; rate as usize * 2];
        for (i, slot) in tuba_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.025).min(1.0);
            *slot = (0.30
                * env
                * ((TAU * 36.71 * lt).sin()
                    + 0.50 * (TAU * 73.42 * lt).sin()
                    + 0.25 * (TAU * 110.13 * lt).sin())) as f32;
        }
        let exp_tuba = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(36.71),
        }];
        let exp_tuba_refs: Vec<&ExpectedEvent> = exp_tuba.iter().collect();
        let tuba_frames = compute_audio_pitch_frames_for_capability(
            &tuba_sig,
            rate,
            reperform::SourceAnalysisCapability::BrassPitched,
        );
        let (tp, tr, _, _) = score_pitched_events_from_audio(
            &exp_tuba_refs,
            &tuba_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let (t_acc, t_oct) = score_continuous_voiced_pitch(
            &exp_tuba_refs,
            &tuba_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert_eq!((tp, tr), (1.0, 1.0));
        assert!(t_acc >= 0.98 && t_oct == 0.0);

        // 3. Solo voice vibrato (+/- 30 cents at 5.5 Hz around 220 Hz)
        let mut vib_sig = vec![0.0_f32; rate as usize * 2];
        let mut phase = 0.0_f64;
        for (i, slot) in vib_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let cents_mod = 30.0 * (TAU * 5.5 * lt).sin();
            let inst_hz = 220.0 * 2.0_f64.powf(cents_mod / 1200.0);
            phase += TAU * inst_hz / fs;
            *slot = (0.28 * (phase.sin() + 0.35 * (2.0 * phase).sin())) as f32;
        }
        let exp_vib = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(220.0),
        }];
        let exp_vib_refs: Vec<&ExpectedEvent> = exp_vib.iter().collect();
        let vib_frames = compute_audio_pitch_frames_for_capability(
            &vib_sig,
            rate,
            reperform::SourceAnalysisCapability::SoloVoice,
        );
        let (v_acc, v_oct) = score_continuous_voiced_pitch(
            &exp_vib_refs,
            &vib_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert!(
            v_acc >= 0.95 && v_oct == 0.0,
            "vibrato acc={v_acc}, oct={v_oct}"
        );

        // 4. Continuous pitch bend (196 Hz -> 220 Hz = +200 cents bend -> single continuous contour)
        let mut bend_sig = vec![0.0_f32; rate as usize * 2];
        let mut b_phase = 0.0_f64;
        for (i, slot) in bend_sig[s1..e1].iter_mut().enumerate() {
            let frac = i as f64 / (e1 - s1) as f64;
            let inst_hz = 196.0 * 2.0_f64.powf((200.0 * frac) / 1200.0);
            b_phase += TAU * inst_hz / fs;
            *slot = (0.28 * (b_phase.sin() + 0.30 * (2.0 * b_phase).sin())) as f32;
        }
        let bend_frames = compute_audio_pitch_frames_for_capability(
            &bend_sig,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let voiced_bend: Vec<f64> = bend_frames.iter().filter_map(|&(_, f)| f).collect();
        assert!(voiced_bend.len() >= 75);
        assert!((voiced_bend.first().unwrap() - 196.0).abs() < 6.0);
        assert!((voiced_bend.last().unwrap() - 220.0).abs() < 6.0);

        // 5. Natural exponential release decay (note decays smoothly below noise gate without false re-triggers)
        let mut decay_sig = vec![0.0_f32; rate as usize * 2];
        let sd = (0.20 * fs) as usize;
        let ed = (1.60 * fs) as usize;
        for (i, slot) in decay_sig[sd..ed].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (-lt / 0.22).exp();
            *slot = (0.35 * env * (TAU * 330.0 * lt).sin()) as f32;
        }
        let decay_frames = compute_audio_pitch_frames_for_capability(
            &decay_sig,
            rate,
            reperform::SourceAnalysisCapability::KeyboardStruckPitched,
        );
        let decay_events = detect_audio_pitched_events(&decay_frames);
        assert_eq!(
            decay_events.len(),
            1,
            "natural decay must not fragment into multiple events"
        );
        assert!(cents_diff(decay_events[0].median_hz, 330.0) < 10.0);

        // 6. Unvoiced broadband breath/fricative noise + silence -> 0% false voicing
        let mut noise_sig = vec![0.0_f32; rate as usize * 2];
        let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
        for slot in &mut noise_sig[s1..e1] {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((rng >> 32) as f64 / f64::from(u32::MAX)) * 2.0 - 1.0;
            *slot = (0.12 * u) as f32;
        }
        let noise_frames = compute_audio_pitch_frames_for_capability(
            &noise_sig,
            rate,
            reperform::SourceAnalysisCapability::SoloVoice,
        );
        let noise_fv = score_unvoiced_false_voicing_rate(&[], &noise_frames).unwrap();
        assert_eq!(
            noise_fv, 0.0,
            "broadband aperiodic noise must report 0 false voicing"
        );

        // 7. Octave error injection on low brass (73.42 Hz synthesized vs 36.71 Hz expected -> MUST FAIL)
        let mut oct_bad = vec![0.0_f32; rate as usize * 2];
        for (i, slot) in oct_bad[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.30 * (TAU * 73.42 * lt).sin()) as f32;
        }
        let oct_frames = compute_audio_pitch_frames_for_capability(
            &oct_bad,
            rate,
            reperform::SourceAnalysisCapability::BrassPitched,
        );
        let (oct_acc, oct_err) = score_continuous_voiced_pitch(
            &exp_tuba_refs,
            &oct_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert_eq!(oct_acc, 0.0);
        assert!(
            oct_err
                > criteria
                    .musical_targets
                    .continuous_voiced_pitch
                    .max_raw_octave_error_rate,
            "2f octave error must exceed 1% ceiling without octave folding (got {oct_err})"
        );

        // 8. Pitched percussion mallet strikes (523.25 Hz + 4f overtone) & high woodwind (2637 Hz)
        let mut mallet_sig = vec![0.0_f32; rate as usize * 2];
        for (on, off, hz) in [(0.20, 0.75, 523.25), (0.90, 1.50, 2637.02)] {
            let ms = (on * fs) as usize;
            let me = (off * fs) as usize;
            for (i, slot) in mallet_sig[ms..me].iter_mut().enumerate() {
                let lt = i as f64 / fs;
                let env = (lt / 0.004).min(1.0) * (-lt / 0.45).exp();
                *slot = (0.30 * env * ((TAU * hz * lt).sin() + 0.20 * (TAU * 4.0 * hz * lt).sin()))
                    as f32;
            }
        }
        let exp_mallet = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.75,
                hz: Some(523.25),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.90,
                offset_s: 1.50,
                hz: Some(2637.02),
            },
        ];
        let exp_mallet_refs: Vec<&ExpectedEvent> = exp_mallet.iter().collect();
        let mallet_frames = compute_audio_pitch_frames_for_capability(
            &mallet_sig,
            rate,
            reperform::SourceAnalysisCapability::PitchedPercussionModal,
        );
        let (mp, mr, _, _) = score_pitched_events_from_audio(
            &exp_mallet_refs,
            &mallet_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert_eq!((mp, mr), (1.0, 1.0));

        // 9. Unpitched percussion noise transients
        let unpitched_buf = synthesize_builtin_control(
            "builtin:ctrl_unpitched_percussion_clicks",
            rate,
            rate as usize * 2,
        )
        .unwrap();
        let exp_hits = [
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.28,
                hz: None,
            },
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 0.70,
                offset_s: 0.78,
                hz: None,
            },
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 1.20,
                offset_s: 1.28,
                hz: None,
            },
        ];
        let exp_hit_refs: Vec<&ExpectedEvent> = exp_hits.iter().collect();
        let (up, ur) = score_unpitched_events(
            &exp_hit_refs,
            &unpitched_buf,
            rate,
            &criteria.musical_targets.unpitched_hits,
        );
        assert_eq!((up, ur), (1.0, 1.0));
    }

    #[test]
    fn priority1_and_2_multipitch_contour_and_resonance_vs_false_excitation_audit() {
        let rate = 48_000_u32;
        let fs = f64::from(rate);
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let criteria: QualificationCriteria =
            serde_json::from_str(&std::fs::read_to_string(criteria_path).unwrap()).unwrap();

        // 1. Priority 1: Identical audio evaluated under V1_0 vs V1_1 isolates pre-onset YIN boundary delta
        let mut onset_sig = vec![0.0_f32; rate as usize * 2];
        let on_i = (0.40 * fs) as usize;
        let off_i = (0.95 * fs) as usize;
        for (i, slot) in onset_sig[on_i..off_i].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.32 * (TAU * 330.0 * lt).sin() + 0.16 * (TAU * 660.0 * lt).sin()) as f32;
        }
        let v1_0_frames = compute_audio_pitch_frames_for_scorer(
            &onset_sig,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
            ScorerVersion::V1_0Checkpoint5Mono,
        );
        let v1_1_frames = compute_audio_pitch_frames_for_scorer(
            &onset_sig,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
            ScorerVersion::V1_1Checkpoint6Mono,
        );
        let v1_0_pre = v1_0_frames
            .iter()
            .filter(|&&(t, f0)| t < 0.395 && f0.is_some())
            .count();
        let v1_1_pre = v1_1_frames
            .iter()
            .filter(|&&(t, f0)| t < 0.395 && f0.is_some())
            .count();
        assert!(
            v1_1_pre == 0 && v1_0_pre >= v1_1_pre,
            "V1_1 pre-onset guard eliminates pre-onset window smear on identical audio (v1_0={v1_0_pre}, v1_1={v1_1_pre})"
        );

        // 2. Priority 2(a): Multi-pitch simultaneous triad (C4 + E4 + G4) passes without octave folding,
        // while octave-corrupted triad (G5 instead of G4) fails!
        let mut triad_good = vec![0.0_f32; rate as usize * 2];
        let mut triad_oct_bad = vec![0.0_f32; rate as usize * 2];
        let ts = (0.25 * fs) as usize;
        let te = (1.05 * fs) as usize;
        for i in 0..(te - ts) {
            let lt = i as f64 / fs;
            let env = (lt / 0.010).min(1.0) * (((te - ts - i) as f64) / (0.015 * fs)).min(1.0);
            let voice = |f0: f64| {
                (TAU * f0 * lt).sin()
                    + 0.42 * (TAU * 2.0 * f0 * lt).sin()
                    + 0.20 * (TAU * 3.0 * f0 * lt).sin()
            };
            triad_good[ts + i] =
                (0.14 * env * (voice(261.63) + voice(329.63) + voice(392.00))) as f32;
            triad_oct_bad[ts + i] =
                (0.14 * env * (voice(261.63) + voice(329.63) + voice(784.00))) as f32;
        }
        let exp_triad = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.25,
                offset_s: 1.05,
                hz: Some(261.63),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.25,
                offset_s: 1.05,
                hz: Some(329.63),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.25,
                offset_s: 1.05,
                hz: Some(392.00),
            },
        ];
        let exp_refs: Vec<&ExpectedEvent> = exp_triad.iter().collect();
        let mp_good_frames = estimate_multi_pitch_frames(
            &triad_good,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let mono_good_frames = compute_audio_pitch_frames(&triad_good, rate);
        let (mp_good, _) = evaluate_multi_pitch_and_mismatch_table(
            "triad_good",
            ScorerVersion::V2_0MultiPitchAndContour,
            &exp_refs,
            &mono_good_frames,
            &mp_good_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert_eq!(mp_good.multi_pitch_recall, Some(1.0));
        assert_eq!(mp_good.multi_pitch_precision, Some(1.0));
        assert_eq!(mp_good.polyphonic_overlap_matched_count, 3);

        let mp_bad_frames = estimate_multi_pitch_frames(
            &triad_oct_bad,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let mono_bad_frames = compute_audio_pitch_frames(&triad_oct_bad, rate);
        let (mp_bad, bad_tbl) = evaluate_multi_pitch_and_mismatch_table(
            "triad_oct_bad",
            ScorerVersion::V2_0MultiPitchAndContour,
            &exp_refs,
            &mono_bad_frames,
            &mp_bad_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert!(
            mp_bad.multi_pitch_recall.unwrap() < 0.75,
            "Octave-shifted voice in triad must NOT match without octave folding: {:?}",
            mp_bad
        );
        assert!(!bad_tbl.unmatched_detected_notes.is_empty());

        // 3. Priority 2(b): Contour evaluator preserves expressive bend/vibrato velocity correlation
        // and catches stair-stepped / flattened pitch!
        let mut ref_bend = vec![0.0_f32; rate as usize * 2];
        let mut dry_faithful = vec![0.0_f32; rate as usize * 2];
        let mut dry_flattened = vec![0.0_f32; rate as usize * 2];
        let mut ph_ref = 0.0_f64;
        let mut ph_faith = 0.0_f64;
        for i in 0..(te - ts) {
            let lt = i as f64 / fs;
            let frac = i as f64 / (te - ts) as f64;
            let cents_expr = 160.0 * frac + 22.0 * (TAU * 5.5 * lt).sin();
            let hz_ref = 220.0 * 2.0_f64.powf(cents_expr / 1200.0);
            let hz_faith = 220.0 * 2.0_f64.powf((cents_expr + 2.0) / 1200.0);
            ph_ref += TAU * hz_ref / fs;
            ph_faith += TAU * hz_faith / fs;
            ref_bend[ts + i] = (0.28 * (ph_ref.sin() + 0.35 * (2.0 * ph_ref).sin())) as f32;
            dry_faithful[ts + i] = (0.28 * (ph_faith.sin() + 0.35 * (2.0 * ph_faith).sin())) as f32;
            dry_flattened[ts + i] =
                (0.28 * ((TAU * 220.0 * lt).sin() + 0.35 * (TAU * 440.0 * lt).sin())) as f32;
        }
        let cont_good = evaluate_reference_vs_dry_contour(
            &ref_bend,
            &dry_faithful,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let cont_flat = evaluate_reference_vs_dry_contour(
            &ref_bend,
            &dry_flattened,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        assert!(
            cont_good.pitch_velocity_correlation.unwrap_or(0.0) > 0.85,
            "Faithful bend+vibrato must have high velocity correlation, got {:?}",
            cont_good.pitch_velocity_correlation
        );
        assert!(
            cont_flat.pitch_velocity_correlation.unwrap_or(1.0) < 0.15,
            "Flattened/quantized pitch must fail velocity correlation, got {:?}",
            cont_flat.pitch_velocity_correlation
        );

        // 4. Priority 2(c): Physical resonance vs false excitation separation
        let mut ref_ring = vec![0.0_f32; rate as usize * 2];
        let mut dry_resonance_only = vec![0.0_f32; rate as usize * 2];
        let mut dry_with_false_blip = vec![0.0_f32; rate as usize * 2];
        let n_on = (0.20 * fs) as usize;
        let n_nom_off = (0.70 * fs) as usize;
        let n_tail_end = (1.25 * fs) as usize;
        for i in n_on..n_tail_end {
            let lt = (i - n_on) as f64 / fs;
            let env = if i < n_nom_off {
                0.30 * (-lt / 0.65).exp()
            } else {
                let tail_t = (i - n_nom_off) as f64 / fs;
                0.30 * (-0.50 / 0.65_f64).exp() * (-tail_t / 0.22).exp()
            };
            let s = (env * ((TAU * 220.0 * lt).sin() + 0.30 * (TAU * 440.0 * lt).sin())) as f32;
            ref_ring[i] = s;
            dry_resonance_only[i] = s;
            dry_with_false_blip[i] = s;
        }
        // Inject a spurious unprompted 370 Hz excitation blip at 1.45-1.75 s (during reference silence)
        let bs = (1.45 * fs) as usize;
        let be = (1.75 * fs) as usize;
        for (i, slot) in dry_with_false_blip[bs..be].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.24 * (TAU * 370.0 * lt).sin()) as f32;
        }
        let exp_single = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.20,
            offset_s: 0.70,
            hz: Some(220.0),
        }];
        let exp_single_refs: Vec<&ExpectedEvent> = exp_single.iter().collect();

        let res_clean_mono = compute_audio_pitch_frames(&dry_resonance_only, rate);
        let res_clean_mp = estimate_multi_pitch_frames(
            &dry_resonance_only,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let rep_clean = evaluate_resonance_vs_false_excitation(
            &exp_single_refs,
            &ref_ring,
            &dry_resonance_only,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
            &res_clean_mono,
            &res_clean_mp,
        );
        assert!(
            rep_clean.physical_resonance_frames > 0 && rep_clean.false_excitation_frames == 0,
            "Causal decaying post-offset tail must classify as physical resonance with 0 false excitation: {:?}",
            rep_clean
        );

        let res_blip_mono = compute_audio_pitch_frames(&dry_with_false_blip, rate);
        let res_blip_mp = estimate_multi_pitch_frames(
            &dry_with_false_blip,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let rep_blip = evaluate_resonance_vs_false_excitation(
            &exp_single_refs,
            &ref_ring,
            &dry_with_false_blip,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
            &res_blip_mono,
            &res_blip_mp,
        );
        assert!(
            rep_blip.false_excitation_frames >= 15 && rep_blip.silent_hallucination_frames >= 15,
            "Spurious post-offset blip must classify as false excitation: {:?}",
            rep_blip
        );
    }

    #[test]
    fn priority5_manual_refinements_alter_session_dry_audio_without_affecting_qualification_campaign(
    ) {
        let rate = 48_000u32;
        let fs = f64::from(rate);
        let mut samples = vec![0.0_f32; (rate as f64 * 1.3) as usize];
        let s0 = (0.15 * fs) as usize;
        let s1 = (0.95 * fs) as usize;
        for (i, slot) in samples[s0..s1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.008).min(1.0) * (-lt / 0.55).exp();
            let sig = (TAU * 220.0 * lt).sin()
                + 0.45 * (TAU * 440.0 * lt).sin()
                + 0.22 * (TAU * 660.0 * lt).sin();
            *slot = (0.35 * env * sig) as f32;
        }
        let sources = studio_catalog::source_catalog();
        let (_, entry) = studio_catalog::find_source_by_id(
            &sources,
            "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_",
        )
        .unwrap();
        let voicing = reperform::VoicingControls::default();

        let (perf, _) = reperform::analyze_for_source(&samples, rate, entry).unwrap();
        let pure_dry = perf
            .synthesize_dry_with_instructions(entry, &voicing, None, None)
            .unwrap();
        let ev_before = perf.evidence_sha256().unwrap();
        assert!(!perf.notes().is_empty());

        let mut instr = reperform::DryRenderInstructions::new(ev_before.clone());
        instr
            .upsert_patch(
                &perf,
                reperform::NoteEditPatch {
                    index: 0,
                    pitch_offset_cents: Some(100.0),
                    pitch_center_blend: Some(0.45),
                    damping_scale: Some(1.30),
                    ..Default::default()
                },
            )
            .unwrap();
        let refined_dry = perf
            .synthesize_dry_with_instructions(entry, &voicing, Some(&instr), None)
            .unwrap();
        assert_eq!(perf.evidence_sha256().unwrap(), ev_before);

        let pure_frames = compute_audio_pitch_frames(&pure_dry, rate);
        let refined_frames = compute_audio_pitch_frames(&refined_dry, rate);
        let median_voiced = |frames: &[(f64, Option<f64>)]| -> f64 {
            let mut v: Vec<f64> = frames
                .iter()
                .filter(|(t, _)| *t >= 0.25 && *t <= 0.75)
                .filter_map(|(_, hz)| *hz)
                .collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v[v.len() / 2]
        };
        let cents_shift: f64 =
            1200.0 * (median_voiced(&refined_frames) / median_voiced(&pure_frames)).log2();
        assert!(
            (cents_shift - 100.0).abs() < 18.0,
            "Expected ~+100c deliberate refinement shift on synthesized dry take, got {cents_shift:.2}c"
        );

        // Removing the patch restores bit-identical unrefined Stage 1 audio while keeping evidence untouched.
        assert!(instr.remove_patch(0));
        assert!(instr.is_empty());
        let restored_dry = perf
            .synthesize_dry_with_instructions(entry, &voicing, Some(&instr), None)
            .unwrap();
        assert_eq!(pure_dry, restored_dry);
        assert_eq!(perf.evidence_sha256().unwrap(), ev_before);
    }

    #[test]
    fn priority3_pitch_coverage_separates_conditional_accuracy_from_total_coverage_and_handles_silence(
    ) {
        // 1. Partial-dropout stream: reference has 100 voiced frames at 440 Hz; reconstructed voices
        // only 40 of those frames (all exact 440 Hz) plus 5 false frames during unvoiced silence.
        let mut ref_frames = Vec::new();
        let mut rec_frames = Vec::new();
        for i in 0..150usize {
            let t = i as f64 * 0.010;
            let r = if i < 100 { Some(440.0) } else { None };
            let d = if i < 40 {
                Some(440.0)
            } else if (110..115).contains(&i) {
                Some(330.0)
            } else {
                None
            };
            ref_frames.push((t, r));
            rec_frames.push((t, d));
        }
        let cov = evaluate_pitch_coverage_from_frames(&ref_frames, &rec_frames, 50.0);
        assert_eq!(cov.total_frames, 150);
        assert_eq!(cov.reference_voiced_frames, 100);
        assert_eq!(cov.reconstructed_voiced_frames, 45);
        assert_eq!(cov.jointly_voiced_frames, 40);
        assert_eq!(cov.correct_jointly_voiced_frames, 40);
        assert_eq!(cov.missed_reference_voicing, 60);
        assert_eq!(cov.false_reconstructed_voicing, 5);
        // Conditional accuracy is 1.0 (40/40), whereas total reference coverage is ONLY 0.40 (40/100)!
        assert_eq!(cov.conditional_pitch_accuracy, Some(1.0));
        assert_eq!(cov.correct_reference_pitch_coverage, Some(0.40));
        assert_eq!(
            cov.correct_reference_pitch_coverage,
            Some(cov.correct_jointly_voiced_frames as f64 / cov.reference_voiced_frames as f64)
        );
        assert_eq!(cov.missed_reference_voicing_rate, Some(0.60));
        assert_eq!(cov.false_reconstructed_voicing_rate, Some(5.0 / 50.0));

        // 2. True silence / zero-denominator handling: reference_voiced_frames == 0 and jointly_voiced_frames == 0
        // MUST yield `None` (JSON `null`), never NaN or division-by-zero, while still counting false reconstructed voicing!
        let silent_ref: Vec<(f64, Option<f64>)> =
            (0..50).map(|i| (i as f64 * 0.01, None)).collect();
        let hallucinated_rec: Vec<(f64, Option<f64>)> = (0..50)
            .map(|i| (i as f64 * 0.01, if i < 3 { Some(220.0) } else { None }))
            .collect();
        let cov_sil = evaluate_pitch_coverage_from_frames(&silent_ref, &hallucinated_rec, 50.0);
        assert_eq!(cov_sil.reference_voiced_frames, 0);
        assert_eq!(cov_sil.reconstructed_voiced_frames, 3);
        assert_eq!(cov_sil.jointly_voiced_frames, 0);
        assert_eq!(cov_sil.correct_jointly_voiced_frames, 0);
        assert_eq!(cov_sil.missed_reference_voicing, 0);
        assert_eq!(cov_sil.false_reconstructed_voicing, 3);
        assert_eq!(cov_sil.conditional_pitch_accuracy, None);
        assert_eq!(cov_sil.correct_reference_pitch_coverage, None);
        assert_eq!(cov_sil.missed_reference_voicing_rate, None);
        assert_eq!(cov_sil.false_reconstructed_voicing_rate, Some(3.0 / 50.0));
    }

    #[test]
    fn priority5_scorer_identity_and_campaign_separate_a0_and_a1_with_immutable_cue_hashes() {
        let id_off = build_scorer_identity_with_placement(
            ScorerVersion::V2_1PitchCoverage,
            "1.1.0",
            "abc",
            false,
            reperform::PitchPlacementMode::Off,
        );
        assert_eq!(id_off.pitch_placement_mode, "off");
        assert!(!id_off.auto_pitch_correction_applied);

        let id_on = build_scorer_identity_with_placement(
            ScorerVersion::V2_1PitchCoverage,
            "1.1.0",
            "abc",
            false,
            reperform::PitchPlacementMode::On,
        );
        assert_eq!(id_on.pitch_placement_mode, "on");
        assert!(id_on.auto_pitch_correction_applied);

        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let tmp_dir =
            std::env::temp_dir().join(format!("spectracraft_p5_qual_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let rep_a0 = run_qualification_campaign_with_options(
            &manifest_path,
            &criteria_path,
            &tmp_dir.join("a0"),
            Some("ctrl_woodwind_flute_sustained"),
            ScorerVersion::V2_1PitchCoverage,
            reperform::PitchPlacementMode::Off,
        )
        .unwrap();
        let rep_a1 = run_qualification_campaign_with_options(
            &manifest_path,
            &criteria_path,
            &tmp_dir.join("a1"),
            Some("ctrl_woodwind_flute_sustained"),
            ScorerVersion::V2_1PitchCoverage,
            reperform::PitchPlacementMode::On,
        )
        .unwrap();
        assert_eq!(rep_a0.scorer_identity.pitch_placement_mode, "off");
        assert_eq!(rep_a1.scorer_identity.pitch_placement_mode, "on");
        assert_eq!(
            rep_a0.cases[0].cue_packet_sha256, rep_a1.cases[0].cue_packet_sha256,
            "A0 and A1 qualification runs must share identical immutable cue_packet_sha256"
        );
        assert_eq!(rep_a0.cases[0].overall_automated_status, "PASS");
        assert_eq!(rep_a1.cases[0].overall_automated_status, "PASS");
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn estimate_multi_pitch_frames_ignores_nan_frames_without_panic() {
        let mut sig = vec![0.25_f32; 8_192];
        sig[500] = f32::NAN;
        let frames = estimate_multi_pitch_frames(
            &sig,
            48_000,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        assert!(!frames.is_empty());
        assert!(frames
            .iter()
            .all(|(t, f0s)| t.is_finite() && f0s.iter().all(|f| f.is_finite())));
        assert!(estimate_multi_pitch_frames(
            &[0.25; 512],
            20,
            reperform::SourceAnalysisCapability::GuitarPitched,
        )
        .iter()
        .all(|(t, f0s)| t.is_finite() && f0s.iter().all(|f| f.is_finite())));
    }
}
