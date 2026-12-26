// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Backend-decoupled qualification campaign runner, historical artifact attribution,
//! evidence packager, and 138-source coverage matrix generator.

use super::controls::{find_catalog_source, synthesize_builtin_control};
use super::scorer::{
    compute_audio_pitch_frames_for_scorer, estimate_multi_pitch_frames,
    evaluate_multi_pitch_and_mismatch_table, evaluate_pitch_coverage,
    evaluate_reference_vs_dry_contour, evaluate_resonance_vs_false_excitation,
    format_mismatch_table_tsv, score_continuous_voiced_pitch, score_pitched_events_from_audio,
    score_unpitched_events, score_unvoiced_false_voicing_rate,
};
use super::types::{
    CaseQualificationResult, ExpectedEvent, FixtureCase, QualificationCriteria,
    QualificationManifest, QualificationRunReport, ScorerIdentity, ScorerVersion,
};
use crate::{digest, qa, sha256_f32_slice, Result};
use sc_instruments::studio_catalog::{
    self, mic_catalog, surface_catalog, MicEntry, SourceEntry, SurfaceEntry,
};
use sc_reperform::reperform::{
    self, PitchPlacementMode, SourceAnalysisCapability, StraightenMode, VoicingControls,
};
use std::path::{Path, PathBuf};

/// Output returned by [`QualificationBackend::analyze_and_render_case`] for one qualification case.
#[derive(Clone, Debug)]
pub struct CaseRenderOutcome {
    pub analyzer_used_label: String,
    pub cues_json: String,
    pub cue_sha: String,
    /// Fraction of Stage 1 frame evidence entries that are `Supported` with `selected_hz.is_some()`.
    pub cue_voiced_fraction: f64,
    pub cue_notes_count: usize,
    pub dry_a: Vec<f32>,
    pub dry_b: Vec<f32>,
    pub bypass_failures: Vec<String>,
}

/// Output returned by [`QualificationBackend::run_legacy_vs_current_routing`] for one real recording.
#[derive(Clone, Debug)]
pub struct RoutingComparisonOutcome {
    pub legacy_analyzer: String,
    pub legacy_cue_sha: String,
    pub legacy_dry: Vec<f32>,
    pub current_analyzer: String,
    pub current_cue_sha: String,
    pub current_dry: Vec<f32>,
}

/// Trait seam allowing `sc-qa` to orchestrate full qualification campaigns without depending on
/// `spectracraft-mono`'s synthesis, region-edit, or post-dry pipeline implementations.
pub trait QualificationBackend {
    #[allow(clippy::too_many_arguments)]
    fn analyze_and_render_case(
        &self,
        samples: &[f32],
        rate: u32,
        source_idx: usize,
        source_entry: &SourceEntry,
        sources: &[SourceEntry],
        mics: &[MicEntry],
        surfaces: &[SurfaceEntry],
        voicing: &VoicingControls,
        check_stage2_to_5_bypass: bool,
    ) -> Result<CaseRenderOutcome>;

    fn run_legacy_vs_current_routing(
        &self,
        samples: &[f32],
        rate: u32,
        source_entry: &SourceEntry,
        source_cap: SourceAnalysisCapability,
        voicing: &VoicingControls,
    ) -> Result<RoutingComparisonOutcome>;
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
        PitchPlacementMode::Off,
    )
}

pub fn build_scorer_identity_with_placement(
    version: ScorerVersion,
    criteria_version: &str,
    criteria_sha256: &str,
    allow_octave_folding: bool,
    pitch_placement_mode: PitchPlacementMode,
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
        auto_pitch_correction_applied: pitch_placement_mode == PitchPlacementMode::On,
        pitch_placement_mode: pitch_placement_mode.as_str().to_string(),
        algorithm_summary: version.algorithm_summary().to_string(),
    }
}

pub fn run_qualification_campaign_with_backend(
    backend: &dyn QualificationBackend,
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
) -> Result<QualificationRunReport> {
    run_qualification_campaign_with_backend_and_options(
        backend,
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
        ScorerVersion::V2_1PitchCoverage,
        PitchPlacementMode::Off,
    )
}

pub fn run_qualification_campaign_with_backend_and_scorer(
    backend: &dyn QualificationBackend,
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
    scorer_version: ScorerVersion,
) -> Result<QualificationRunReport> {
    run_qualification_campaign_with_backend_and_options(
        backend,
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
        scorer_version,
        PitchPlacementMode::Off,
    )
}

pub fn run_qualification_campaign_with_backend_and_options(
    backend: &dyn QualificationBackend,
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
    scorer_version: ScorerVersion,
    pitch_placement_mode: PitchPlacementMode,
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
            backend,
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
pub fn evaluate_case(
    backend: &dyn QualificationBackend,
    case: &FixtureCase,
    criteria: &QualificationCriteria,
    sources: &[SourceEntry],
    mics: &[MicEntry],
    surfaces: &[SurfaceEntry],
    out_dir: &Path,
    scorer_version: ScorerVersion,
    pitch_placement_mode: PitchPlacementMode,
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
            let sha = sha256_f32_slice(&buf);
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
    let source_cap = super::capability::source_analysis_capability(source_entry);
    let unsupported_capabilities: Vec<String> = case
        .required_capabilities
        .iter()
        .filter(|req| !reperform::capability_supports_requirement(source_cap, req))
        .cloned()
        .collect();

    let voicing = VoicingControls {
        pitch_placement_mode,
        ..VoicingControls::default()
    };
    debug_assert_eq!(voicing.straighten_mode, StraightenMode::Off);

    let render = backend.analyze_and_render_case(
        &samples,
        rate,
        source_idx,
        source_entry,
        sources,
        mics,
        surfaces,
        &voicing,
        criteria.technical_gates.require_stage2_to_5_identity_bypass,
    )?;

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
    if criteria.technical_gates.require_deterministic_repeat_render && render.dry_a != render.dry_b
    {
        tech_failures
            .push("Repeated source-free dry renders were not sample-identical".to_string());
    }
    if criteria.technical_gates.require_all_samples_finite
        && render.dry_a.iter().any(|s| !s.is_finite())
    {
        tech_failures.push("Dry output contains NaN or Inf sample".to_string());
    }
    let peak = render
        .dry_a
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
        && render.dry_a.len() != samples.len()
    {
        tech_failures.push(format!(
            "Dry frame count {} != input frame count {}",
            render.dry_a.len(),
            samples.len()
        ));
    }
    let is_silence_case = case.case_id.contains("silence");
    let dry_rms = if render.dry_a.is_empty() {
        0.0
    } else {
        (render
            .dry_a
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / render.dry_a.len() as f64)
            .sqrt()
    };
    if !is_silence_case && dry_rms < criteria.technical_gates.min_non_silent_rms {
        tech_failures.push(format!(
            "Dry RMS {:.6} below non-silent minimum {:.6}",
            dry_rms, criteria.technical_gates.min_non_silent_rms
        ));
    }
    tech_failures.extend(render.bypass_failures);

    // Save retained case artifacts (cue packet + dry WAV when finite and non-empty)
    if case.case_id.is_empty()
        || case.case_id == "."
        || case.case_id == ".."
        || case.case_id.contains('/')
        || case.case_id.contains('\\')
        || case.case_id.contains('\0')
        || !matches!(
            Path::new(&case.case_id)
                .components()
                .collect::<Vec<_>>()
                .as_slice(),
            [std::path::Component::Normal(_)]
        )
    {
        return Err(format!(
            "Unsafe case_id '{}' rejected (must be a single normal filename component)",
            case.case_id
        )
        .into());
    }
    let case_dir = out_dir.join(&case.case_id);
    std::fs::create_dir_all(&case_dir)?;
    std::fs::write(case_dir.join("cues.json"), &render.cues_json)?;
    let dry_wav_path = case_dir.join("dry_candidate.wav");
    if dry_wav_path.exists() {
        let _ = std::fs::remove_file(&dry_wav_path);
    }
    if crate::valid_rate(rate)
        && !render.dry_a.is_empty()
        && render.dry_a.iter().all(|s| s.is_finite())
    {
        qa::write_float_wav_unscaled(rate, &render.dry_a, &dry_wav_path)?;
    } else if tech_failures.is_empty() {
        tech_failures.push(
            "Dry candidate audio skipped WAV serialization due to empty buffer, invalid rate, or non-finite samples"
                .to_string(),
        );
    }
    let dry_sha = sha256_f32_slice(&render.dry_a);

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
        compute_audio_pitch_frames_for_scorer(&render.dry_a, rate, source_cap, scorer_version);
    let (
        multi_pitch_report,
        pitch_coverage_report,
        contour_report,
        resonance_report,
        mismatch_table_path,
    ) = if scorer_version.includes_v2_diagnostics() {
        let multi_frames = estimate_multi_pitch_frames(&render.dry_a, rate, source_cap);
        let (mp_rep, mismatch_tbl) = evaluate_multi_pitch_and_mismatch_table(
            &case.case_id,
            scorer_version,
            &pitched_expected,
            &audio_pitch_frames,
            &multi_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let cov_rep = if source_cap != SourceAnalysisCapability::UnpitchedPercussionTransient {
            Some(evaluate_pitch_coverage(
                &samples,
                &render.dry_a,
                rate,
                source_cap,
            ))
        } else {
            None
        };
        let cont_rep = if !is_silence_case
            && source_cap != SourceAnalysisCapability::UnpitchedPercussionTransient
        {
            Some(evaluate_reference_vs_dry_contour(
                &samples,
                &render.dry_a,
                rate,
                source_cap,
            ))
        } else {
            None
        };
        let res_rep = evaluate_resonance_vs_false_excitation(
            &pitched_expected,
            &samples,
            &render.dry_a,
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
        let cue_fv_rate = render.cue_voiced_fraction;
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
            || render.cue_notes_count > 0
            || dry_rms > 1e-6
        {
            musical_failures.push(format!(
                "True-silence control produced false voicing rate {:.4} (cue={:.4}, audio={:.4}), notes={}, dry_rms={:.6}",
                fv_rate,
                cue_fv_rate,
                audio_fv_rate,
                render.cue_notes_count,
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
                &render.dry_a,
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
        analyzer_used: render.analyzer_used_label,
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
        cue_packet_sha256: Some(render.cue_sha),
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
    source_cap: SourceAnalysisCapability,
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
        "dry_output_sha256": sha256_f32_slice(dry),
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
pub fn run_identical_scorer_baseline_attribution_with_backend(
    backend: &dyn QualificationBackend,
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
        }
        let (spec, samples) = qa::read_audio(&wav_path)?;
        if spec.channels != 1 {
            continue;
        }
        let rate = spec.sample_rate;
        let source_cap = super::capability::source_analysis_capability(source_entry);

        let cmp = backend.run_legacy_vs_current_routing(
            &samples,
            rate,
            source_entry,
            source_cap,
            &voicing,
        )?;
        let audio_identical = cmp.legacy_dry == cmp.current_dry;
        let legacy_eval = score_rendered_audio_under_identical_scorers(
            case,
            &samples,
            &cmp.legacy_dry,
            rate,
            source_cap,
            &criteria,
        );
        let cur_eval = if audio_identical {
            legacy_eval.clone()
        } else {
            score_rendered_audio_under_identical_scorers(
                case,
                &samples,
                &cmp.current_dry,
                rate,
                source_cap,
                &criteria,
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
                "analyzer_used": cmp.legacy_analyzer,
                "cue_packet_sha256": cmp.legacy_cue_sha,
                "scores_by_identical_scorer": legacy_eval,
            },
            "current_audio": {
                "analyzer_used": cmp.current_analyzer,
                "cue_packet_sha256": cmp.current_cue_sha,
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
    if let Some(parent) = out_json_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&doc)?;
    text.push('\n');
    qa::atomic_write_bytes(out_json_path, text.as_bytes())?;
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
        let source_cap = super::capability::source_analysis_capability(source_entry);

        if case.case_id.is_empty()
            || case.case_id == "."
            || case.case_id == ".."
            || case.case_id.contains('/')
            || case.case_id.contains('\\')
            || case.case_id.contains('\0')
            || !matches!(
                Path::new(&case.case_id)
                    .components()
                    .collect::<Vec<_>>()
                    .as_slice(),
                [std::path::Component::Normal(_)]
            )
        {
            return Err(format!("Unsafe historical case_id '{}' rejected", case.case_id).into());
        }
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
            let dry_pcm_sha = sha256_f32_slice(&dry_samples);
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
    if let Some(parent) = out_json_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&doc)?;
    text.push('\n');
    qa::atomic_write_bytes(out_json_path, text.as_bytes())?;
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

/// Priority 1 & 4 Separate Recoverable Qualification Evidence Packager.
pub fn package_qualification_evidence_with_backend(
    backend: &dyn QualificationBackend,
    manifest_path: &Path,
    criteria_path: &Path,
    package_dir: &Path,
) -> Result<serde_json::Value> {
    package_qualification_evidence_with_backend_and_placement(
        backend,
        manifest_path,
        criteria_path,
        package_dir,
        PitchPlacementMode::Off,
    )
}

pub fn package_qualification_evidence_with_backend_and_placement(
    backend: &dyn QualificationBackend,
    manifest_path: &Path,
    criteria_path: &Path,
    package_dir: &Path,
    pitch_placement_mode: PitchPlacementMode,
) -> Result<serde_json::Value> {
    std::fs::create_dir_all(package_dir)?;
    let cases_dir = package_dir.join("cases");
    std::fs::create_dir_all(&cases_dir)?;

    let report = run_qualification_campaign_with_backend_and_options(
        backend,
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
                let rel = rf
                    .strip_prefix(&refs_src)
                    .map_err(|_| "Reference annotation path fell outside references directory")?;
                let dst = refs_dst.join(rel);
                if let Some(parent) = dst.parent().filter(|p| !p.as_os_str().is_empty()) {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(&rf, dst)?;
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
        let desc = super::capability::describe_source_capability(src);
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

/// Write `coverage-matrix.json` atomically via `qa::atomic_write_bytes` from Rust.
pub fn generate_coverage_matrix_file(
    manifest_path: &Path,
    out_path: &Path,
) -> Result<serde_json::Value> {
    let matrix = build_coverage_matrix(manifest_path)?;
    let mut text = serde_json::to_string_pretty(&matrix)?;
    text.push('\n');
    qa::atomic_write_bytes(out_path, text.as_bytes())?;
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

    struct PanicBackend;

    impl QualificationBackend for PanicBackend {
        fn analyze_and_render_case(
            &self,
            _samples: &[f32],
            _rate: u32,
            _source_idx: usize,
            _source_entry: &SourceEntry,
            _sources: &[SourceEntry],
            _mics: &[MicEntry],
            _surfaces: &[SurfaceEntry],
            _voicing: &VoicingControls,
            _check_stage2_to_5_bypass: bool,
        ) -> Result<CaseRenderOutcome> {
            Err("backend must not be called for blocked cases".into())
        }

        fn run_legacy_vs_current_routing(
            &self,
            _samples: &[f32],
            _rate: u32,
            _source_entry: &SourceEntry,
            _source_cap: SourceAnalysisCapability,
            _voicing: &VoicingControls,
        ) -> Result<RoutingComparisonOutcome> {
            Err("backend must not be called in pure unit test".into())
        }
    }

    fn qual_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spectracraft-mono/source-qualification")
    }

    #[test]
    fn coverage_matrix_matches_138_source_catalog_ids() {
        let matrix_path = qual_dir().join("coverage-matrix.json");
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
        let manifest_path = qual_dir().join("manifest.json");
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
    fn f14_stereo_wav_with_expected_channels_2_is_unconditionally_blocked() {
        let dir =
            std::env::temp_dir().join(format!("sc-qa-qual-f14-stereo-{}", std::process::id()));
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
        let criteria: QualificationCriteria = serde_json::from_str(
            &std::fs::read_to_string(qual_dir().join("criteria.json")).unwrap(),
        )
        .unwrap();
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = mic_catalog();
        let surfaces = surface_catalog();

        let res = evaluate_case(
            &PanicBackend,
            &case,
            &criteria,
            &sources,
            &mics,
            &surfaces,
            &dir,
            ScorerVersion::V2_0MultiPitchAndContour,
            PitchPlacementMode::Off,
        )
        .unwrap();
        assert_eq!(res.asset_provenance_status, "BLOCKED");
        assert_eq!(res.application_surface_status, "NOT RUN");
        assert_eq!(res.overall_automated_status, "BLOCKED");
        assert!(res.detail.contains("1-channel"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
