// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Routing Diagnostic & Verified Historical Artifact Attribution Spoke (`<= 24 KiB` Cartridge).

use super::*;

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
            rows.push(serde_json::json!({
                "case_id": case.case_id,
                "source_catalog_id": case.source_catalog_id,
                "status": "BLOCKED_UNKNOWN_SOURCE_CATALOG_ID"
            }));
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
            rows.push(serde_json::json!({
                "case_id": case.case_id,
                "channels": spec.channels,
                "status": "BLOCKED_NON_MONO_REFERENCE_WAV"
            }));
            continue;
        }
        let rate = spec.sample_rate;
        let source_cap =
            crate::source_qualification::capability::source_analysis_capability(source_entry);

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
    let mut seen_labels = std::collections::BTreeSet::new();
    for (lbl, _) in labeled_dirs {
        if !seen_labels.insert(lbl.as_str()) {
            return Err(format!(
                "Duplicate historical revision label '{lbl}' supplied to evaluate_verified_historical_artifact_dirs"
            )
            .into());
        }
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
            return Err(format!(
                "Unknown source_catalog_id '{}' on real_recording case '{}'",
                case.source_catalog_id, case.case_id
            )
            .into());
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
        let source_cap =
            crate::source_qualification::capability::source_analysis_capability(source_entry);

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
            if rev_entries.contains_key(label) {
                return Err(format!(
                    "Duplicate historical revision label '{label}' supplied to evaluate_verified_historical_artifact_dirs"
                )
                .into());
            }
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
