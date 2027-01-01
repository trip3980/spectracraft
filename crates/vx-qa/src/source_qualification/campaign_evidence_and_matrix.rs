// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Recoverable qualification evidence packager and 138-source coverage matrix generator.
//!
//! Assembles deterministic SHA-256 evidence manifests without redistributing third-party audio
//! and builds `coverage-matrix.json` directly from `studio_catalog` and `describe_source_capability`.

use super::*;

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
    qa::atomic_write_bytes(
        &package_dir.join("qualification-report.json"),
        report_text.as_bytes(),
    )?;

    let mut scorer_text = serde_json::to_string_pretty(&report.scorer_identity)?;
    scorer_text.push('\n');
    qa::atomic_write_bytes(
        &package_dir.join("scorer-identity.json"),
        scorer_text.as_bytes(),
    )?;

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
    qa::atomic_write_bytes(
        &package_dir.join("original-recordings-hashes.json"),
        orig_hashes_text.as_bytes(),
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
    qa::atomic_write_bytes(&sha_manifest_path, sha_body.as_bytes())?;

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
        let desc = super::super::describe_source_capability(src);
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
                "desktop_native": "NOT RUN",
                "tauri_packaged": "NOT RUN"
            },
            "limitations": desc.limitations,
        }));
    }

    Ok(serde_json::json!({
        "schema_version": "1.0.0",
        "generated_from": "vectracraft-mono/capture-reference/source-profiles-138.json + vectracraft_mono::reperform::describe_source_capability",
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
