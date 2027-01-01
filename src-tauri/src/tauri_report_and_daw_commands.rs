// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tauri 2 IPC commands for blind Before/After technical reports and universal DAW interchange export.

use super::*;
use vectracraft_mono::{
    book_priors::{AcousticHdrSolidPipeline, HdrSolidGradingControls, CATALOG_204},
    daw_bridge::{
        export_for_editor_protected, markers_from_performance, vector_stem_tracks_from_cached,
        EditorTarget, ExportBitDepth, InterchangeExportRequest, StemTrack,
    },
    report_export, technical_report,
};

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn generate_technical_report(
    session_id: String,
    cues_run_id: String,
    pipeline_run_id: String,
    title: String,
    pipeline_label: String,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (source_wav, after_wav, work_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, _cues) = rec.resolve_cues_run(Some(&cues_run_id))?;
        let pipe_opt =
            rec.resolve_pipeline_run_for_dry(Some(&pipeline_run_id), Some(&cues_run_id))?;
        (
            rec.source_wav.clone(),
            pipe_opt.unwrap_or(dry),
            rec.work_dir.clone(),
        )
    };

    let report_id = next_uid("rep");
    let report_dir = work_dir.join("reports").join(&report_id);
    let report_dir_bg = report_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (sb, before) =
            qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let (sa, after) =
            qa::read_audio(&after_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if sb.sample_rate != sa.sample_rate {
            return Err(TauriError::invalid(
                "Sample rate mismatch between before and after WAVs.",
            ));
        }
        if !(8_000..=384_000).contains(&sb.sample_rate) {
            return Err(TauriError::invalid(
                "Technical report audio sample rate must be within 8,000..=384,000 Hz.",
            ));
        }
        if before.is_empty() || after.is_empty() {
            return Err(TauriError::invalid(
                "Technical report requires non-empty before and after audio buffers.",
            ));
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled(
                "Technical report generation cancelled.",
            ));
        }
        let report = technical_report::build_technical_report(
            &before,
            &after,
            sb.sample_rate,
            &sanitize_ipc_title(&title),
            &sanitize_ipc_title(&pipeline_label),
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled(
                "Technical report generation cancelled.",
            ));
        }

        ensure_private_dir(&report_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let report_json = report_dir_bg.join("report.json");
        let bytes =
            serde_json::to_vec_pretty(&report).map_err(|e| TauriError::internal(e.to_string()))?;
        report_export::atomic_write_bytes(&report_json, &bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((report, report_json))
    })
    .await;

    let (report, report_json) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&report_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    let Some(rec) = guard.sessions.get_mut(&session_id) else {
        let _ = std::fs::remove_dir_all(&report_dir);
        return Err(TauriError::not_found("Session not found"));
    };
    let rollback = rec.rollback_point();
    rec.record_report_run(report_id.clone(), report_json);
    if let Err(err) = rec.persist_manifest() {
        rec.restore_rollback_point(rollback);
        let _ = std::fs::remove_dir_all(&report_dir);
        return Err(err.into());
    }

    Ok(serde_json::json!({
        "reportId": report_id,
        "report": report,
    }))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn export_technical_report(
    session_id: String,
    report_id: String,
    format: String,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let fmt = format.trim().to_ascii_lowercase();
    let ext = match fmt.as_str() {
        "pdf" => "pdf",
        "markdown" | "md" => "md",
        "docx" => "docx",
        _ => {
            return Err(TauriError::invalid(
                "Unsupported report format (expected pdf, markdown, or docx).",
            ))
        }
    };

    let cache_key = format!("{report_id}:{ext}");
    let report_json = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Some((existing_handle, existing_filename, existing_receipt)) =
            rec.report_exports.get(&cache_key)
        {
            if guard.registry.resolve(existing_handle).is_ok() {
                return Ok(serde_json::json!({
                    "url": existing_handle,
                    "downloadUrl": existing_handle,
                    "filename": existing_filename,
                    "receipt": existing_receipt,
                    "format": ext,
                    "cached": true,
                }));
            }
        }
        rec.report_run_path(&report_id)
            .cloned()
            .ok_or_else(|| TauriError::not_found("Requested technical report was not found."))?
    };

    let filename = format!("technical-report.{ext}");
    let out_dir = report_json.parent().ok_or_else(|| {
        TauriError::internal("Technical report manifest path has no parent directory.")
    })?;
    let out_path = out_dir.join(&filename);
    let out_path_bg = out_path.clone();

    let receipt = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let report: technical_report::TechnicalReport = serde_json::from_reader(
            std::fs::File::open(&report_json).map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Report export cancelled."));
        }
        let receipt = report_export::export_report(&report, &out_path_bg, &fmt)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            let _ = std::fs::remove_file(&out_path_bg);
            return Err(TauriError::cancelled("Report export cancelled."));
        }
        Ok(receipt)
    })
    .await?;

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    if !guard.sessions.contains_key(&session_id) {
        let _ = std::fs::remove_file(&out_path);
        return Err(TauriError::not_found("Session not found"));
    }
    let handle = guard.registry.register(&out_path)?;
    if let Some(rec) = guard.sessions.get_mut(&session_id) {
        rec.report_exports.insert(
            cache_key,
            (handle.clone(), filename.clone(), receipt.clone()),
        );
    }

    Ok(serde_json::json!({
        "url": handle,
        "downloadUrl": handle,
        "filename": filename,
        "receipt": receipt,
        "format": ext,
        "cached": false,
    }))
}

#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn export_daw_interchange(
    session_id: String,
    target: String,
    bit_depth: String,
    cues_run_id: String,
    pipeline_run_id: String,
    include_vector_stems: Option<bool>,
    include_removed_air: Option<bool>,
    book_prior_id: Option<String>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let editor_target = EditorTarget::from_id(&target).ok_or_else(|| {
        TauriError::invalid("Unsupported DAW target (expected audition, logic, daw, or soundcraft)")
    })?;
    let depth = ExportBitDepth::from_id(&bit_depth)
        .ok_or_else(|| TauriError::invalid("Unsupported bit depth (expected 24 or 32)"))?;
    let want_vector_stems = include_vector_stems.unwrap_or(false);
    let want_removed_air = include_removed_air.unwrap_or(false);
    let prior_idx = match book_prior_id.as_deref() {
        Some(raw) if !raw.trim().is_empty() => CATALOG_204
            .iter()
            .position(|p| p.id == raw.trim())
            .ok_or_else(|| TauriError::invalid("Unknown bookPriorId in CATALOG_204"))?,
        _ => 0,
    };

    let (source_wav, dry_wav, final_wav, cues_path, title, out_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, cues) = rec.resolve_cues_run(Some(&cues_run_id))?;
        let pipe_opt =
            rec.resolve_pipeline_run_for_dry(Some(&pipeline_run_id), Some(&cues_run_id))?;
        let out_dir = rec.work_dir.join("daw-interchange").join(format!(
            "{}-{}",
            editor_target.id(),
            next_uid("daw")
        ));
        (
            rec.source_wav.clone(),
            dry.clone(),
            pipe_opt.unwrap_or(dry),
            cues,
            rec.label.clone(),
            out_dir,
        )
    };
    let out_dir_bg = out_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (dry_spec, dry_samples) =
            qa::read_audio(&dry_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let (final_spec, final_samples) =
            qa::read_audio(&final_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if dry_spec.channels != 1 || final_spec.channels != 1 {
            return Err(TauriError::invalid(
                "Expected mono WAV stems for DAW interchange export",
            ));
        }
        if dry_spec.sample_rate != final_spec.sample_rate {
            return Err(TauriError::invalid(
                "Sample rate mismatch between dry and final stems",
            ));
        }
        if !(8_000..=384_000).contains(&dry_spec.sample_rate) {
            return Err(TauriError::invalid(
                "DAW interchange sample rate must be within 8,000..=384,000 Hz.",
            ));
        }
        if dry_samples.is_empty() || final_samples.is_empty() {
            return Err(TauriError::invalid(
                "DAW interchange requires non-empty dry and final stems.",
            ));
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("DAW interchange export cancelled."));
        }

        let markers = std::fs::File::open(&cues_path)
            .ok()
            .and_then(|f| serde_json::from_reader::<_, Performance>(f).ok())
            .filter(|perf| perf.validate_source_free_packet().is_ok())
            .map(|perf| markers_from_performance(&perf))
            .unwrap_or_default();

        let cached_vector_opt = if want_vector_stems {
            let controls = HdrSolidGradingControls {
                max_waves_per_slice: 32,
                ..Default::default()
            };
            Some(AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &dry_samples,
                dry_spec.sample_rate,
                &CATALOG_204[prior_idx],
                &[],
                &controls,
            ))
        } else {
            None
        };

        let mut stems = vec![
            StemTrack {
                name: "Dry Take (Stage 1)",
                slug: "dry-take",
                samples: &dry_samples,
            },
            StemTrack {
                name: "Final Take (Stages 3-5)",
                slug: "final-take",
                samples: &final_samples,
            },
        ];
        if let Some(ref cached) = cached_vector_opt {
            stems.extend(vector_stem_tracks_from_cached(cached, want_removed_air));
        }

        // Audit M10: Never fabricate a default AudioPipelineEngine snapshot when no live snapshot exists.
        // Audit H02: Protect original source recording during staged DAW bundle export.
        let clean_title = sanitize_ipc_title(&title);
        let req = InterchangeExportRequest {
            session_title: &clean_title,
            sample_rate: dry_spec.sample_rate,
            bit_depth: depth,
            target: editor_target,
            stems: &stems,
            markers: &markers,
            engine_state: None,
            source_signature_note: Some(
                "Engine state snapshot was not supplied for this export; no default engine state was fabricated.",
            ),
        };
        let receipt = export_for_editor_protected(&out_dir_bg, &req, Some(source_wav.as_path()))
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("DAW interchange export cancelled."));
        }
        Ok(receipt)
    })
    .await;

    let receipt = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&out_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    if !guard.sessions.contains_key(&session_id) {
        let _ = std::fs::remove_dir_all(&out_dir);
        return Err(TauriError::not_found("Session not found"));
    }
    let mut files = Vec::with_capacity(receipt.assets.len());
    for asset in &receipt.assets {
        let abs = out_dir.join(&asset.relative_path);
        let handle = guard.registry.register(&abs).ok();
        files.push(serde_json::json!({
            "role": asset.role,
            "relative_path": asset.relative_path,
            "sha256": asset.sha256,
            "bytes": asset.bytes,
            "downloadUrl": handle,
        }));
    }

    Ok(serde_json::json!({
        "target_id": receipt.target_id,
        "target_name": receipt.target_name,
        "sample_rate": receipt.sample_rate,
        "bit_depth": receipt.bit_depth,
        "stem_count": receipt.stem_count,
        "marker_count": receipt.marker_count,
        "original_audio_opened": receipt.original_audio_opened,
        "files": files,
    }))
}
