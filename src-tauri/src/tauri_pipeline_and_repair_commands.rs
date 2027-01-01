// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tauri 2 IPC commands for post-dry pipeline rendering, gap repair, layer/gap window
//! validation, and Stage 4 guitar variant exports (peeled from `tauri_render_and_export_commands.rs`).

use super::*;
use vectracraft_mono::{
    capture::DryReviewStatus,
    gap,
    pipeline::{
        run_post_dry_pipeline, write_wav_f32_atomic_with_hash, PluginSlotConfig,
        PostDryPipelineConfig,
    },
    reperform::measure_spectral_summary,
};

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `micEnabled`, `roomEnabled`, `rigConfig`, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn pipeline_render(
    session_id: String,
    mic_enabled: bool,
    room_enabled: bool,
    rig_config: serde_json::Value,
    plugin_slot: Option<serde_json::Value>,
    cues_run_id: Option<String>,
    preamp_drive: Option<f64>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let safe_drive = match preamp_drive {
        Some(v) if !v.is_finite() => {
            return Err(TauriError::invalid("preamp_drive must be a finite number."));
        }
        Some(v) => v.clamp(0.0, 1.0),
        None => 0.0,
    };

    let (dry_path, work_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, _cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (dry, rec.work_dir.clone())
    };

    let run_id = next_uid("pipe");
    let run_dir = work_dir.join("pipeline-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, cached_dry) =
            qa::read_audio(&dry_path).map_err(|e| TauriError::internal(e.to_string()))?;
        if cached_dry.is_empty() {
            return Err(TauriError::invalid("Dry WAV contains zero audio frames."));
        }
        if !(8_000..=384_000).contains(&spec.sample_rate) {
            return Err(TauriError::invalid(
                "Dry WAV sample rate must be within 8,000..=384,000 Hz.",
            ));
        }
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = studio_catalog::mic_catalog();
        let surfaces = studio_catalog::surface_catalog();
        let rig = parse_studio_rig_config(&rig_config, &sources, &mics, &surfaces)?;
        let parsed_slot: PluginSlotConfig = match plugin_slot {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid pluginSlot payload: {e}")))?,
            _ => PluginSlotConfig::default(),
        };

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Pipeline render cancelled."));
        }
        let pipe_cfg = PostDryPipelineConfig {
            mic_enabled,
            room_enabled,
            rig: rig.clone(),
            plugin_slot: parsed_slot,
            preamp_drive: safe_drive,
        };
        let out_res = run_post_dry_pipeline(
            &cached_dry,
            spec.sample_rate,
            &pipe_cfg,
            &sources,
            &mics,
            &surfaces,
        );
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Pipeline render cancelled."));
        }

        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_wav = run_dir_bg.join("pipeline.wav");
        let wav_sha = write_wav_f32_atomic_with_hash(&out_wav, spec.sample_rate, &out_res.samples)
            .map_err(|e| TauriError::internal(e.to_string()))?
            .sha256;
        let spectral = measure_spectral_summary(&out_res.samples, spec.sample_rate);
        let acoustic_analysis = acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
        Ok((
            out_wav,
            wav_sha,
            out_res.samples.len(),
            spec.sample_rate,
            out_res.summary,
            spectral,
            acoustic_analysis,
        ))
    })
    .await;

    let (out_wav, wav_sha, sample_len, sample_rate, summary, spectral, acoustic_analysis) =
        match bg_res {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&run_dir);
                return Err(e);
            }
        };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    {
        let Some(rec) = guard.sessions.get_mut(&session_id) else {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(TauriError::not_found("Session not found"));
        };
        let rollback = rec.rollback_point();
        rec.record_pipeline_run(run_id.clone(), cues_run_id.as_deref(), out_wav.clone());
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
    }
    let wav_handle = guard.registry.register(&out_wav)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "wavUrl": wav_handle,
        "wav_sha256": wav_sha,
        "samples": sample_len,
        "sample_rate": sample_rate,
        "summary": summary,
        "spectral": spectral,
        "acoustic_analysis": acoustic_analysis,
    }))
}

pub(crate) fn resolve_layer_analysis_window(
    total_frames: usize,
    sample_rate: u32,
    start_s: f64,
    end_s: f64,
) -> Result<(usize, usize), TauriError> {
    if !start_s.is_finite() || !end_s.is_finite() {
        return Err(TauriError::invalid(
            "start_s and end_s must be finite numbers.",
        ));
    }
    if !(8_000..=384_000).contains(&sample_rate) {
        return Err(TauriError::invalid(
            "Audio sample rate must be within 8,000..=384,000 Hz.",
        ));
    }
    if total_frames == 0 {
        return Err(TauriError::invalid("Audio contains zero frames."));
    }
    let total_dur = total_frames as f64 / f64::from(sample_rate);
    let clamped_start = start_s.clamp(0.0, total_dur);
    let max_end = (clamped_start + 29.5).min(total_dur);
    let clamped_end = end_s.clamp(clamped_start, max_end);
    let s0 = ((clamped_start * f64::from(sample_rate)).floor() as usize).min(total_frames);
    let s1 = ((clamped_end * f64::from(sample_rate)).ceil() as usize).min(total_frames);
    let min_frames = ((f64::from(sample_rate) * 0.2).round() as usize).max(1);
    if s1.saturating_sub(s0) < min_frames {
        return Err(TauriError::invalid(
            "Selected layer window must be at least 0.2 seconds.",
        ));
    }
    Ok((s0, s1))
}

pub(crate) fn resolve_gap_repair_bounds(
    total_frames: usize,
    sample_rate: u32,
    start_s: f64,
    gap_ms: f64,
) -> Result<(usize, usize, f64, f64), TauriError> {
    if !start_s.is_finite() || !gap_ms.is_finite() {
        return Err(TauriError::invalid(
            "start_s and gap_ms must be finite numbers.",
        ));
    }
    if !(8_000..=384_000).contains(&sample_rate) {
        return Err(TauriError::invalid(
            "Audio sample rate must be within 8,000..=384,000 Hz.",
        ));
    }
    if total_frames == 0 {
        return Err(TauriError::invalid("Audio contains zero frames."));
    }
    let total_dur = total_frames as f64 / f64::from(sample_rate);
    let safe_start_s = start_s.clamp(0.0, total_dur);
    let safe_gap_ms = gap_ms.clamp(0.25, 4.0);
    let start_frame = ((safe_start_s * f64::from(sample_rate)).round() as usize).min(total_frames);
    let gap_frames = ((safe_gap_ms * 0.001 * f64::from(sample_rate)).round() as usize).max(1);
    let end_frame = start_frame.saturating_add(gap_frames).min(total_frames);
    if end_frame <= start_frame {
        return Err(TauriError::invalid(
            "Selected gap interval falls past the end of the audio buffer.",
        ));
    }
    Ok((start_frame, end_frame, safe_start_s, safe_gap_ms))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn repair_gap(
    session_id: String,
    start_s: f64,
    gap_ms: f64,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !start_s.is_finite() || !gap_ms.is_finite() {
        return Err(TauriError::invalid(
            "start_s and gap_ms must be finite numbers.",
        ));
    }
    let (source_wav, work_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        (rec.source_wav.clone(), rec.work_dir.clone())
    };
    let run_id = next_uid("gap");
    let run_dir = work_dir.join("gap-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    enum GapOutcome {
        Filled {
            out_wav: PathBuf,
            start_frame: usize,
            end_frame: usize,
            safe_start_s: f64,
            safe_gap_ms: f64,
            rate: u32,
            source_sha: String,
            repaired_sha: String,
        },
        Declined {
            start_frame: usize,
            end_frame: usize,
            safe_start_s: f64,
            safe_gap_ms: f64,
            rate: u32,
            source_sha: String,
            message: String,
        },
    }

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, samples) =
            qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let rate = spec.sample_rate;
        let (start_frame, end_frame, safe_start_s, safe_gap_ms) =
            resolve_gap_repair_bounds(samples.len(), rate, start_s, gap_ms)?;

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Gap repair cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_wav = run_dir_bg.join("repaired.wav");
        let source_sha = sha256_file(&source_wav)?;
        match gap::repair_wav(&source_wav, &out_wav, start_frame, end_frame) {
            Ok(_) => {
                if is_job_cancelled(&cancel) {
                    return Err(TauriError::cancelled("Gap repair cancelled."));
                }
                let repaired_sha = sha256_file(&out_wav)?;
                Ok(GapOutcome::Filled {
                    out_wav,
                    start_frame,
                    end_frame,
                    safe_start_s,
                    safe_gap_ms,
                    rate,
                    source_sha,
                    repaired_sha,
                })
            }
            Err(err) => Ok(GapOutcome::Declined {
                start_frame,
                end_frame,
                safe_start_s,
                safe_gap_ms,
                rate,
                source_sha,
                message: sanitize_tauri_error(err),
            }),
        }
    })
    .await;

    let outcome = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(e);
        }
    };

    match outcome {
        GapOutcome::Filled {
            out_wav,
            start_frame,
            end_frame,
            safe_start_s,
            safe_gap_ms,
            rate,
            source_sha,
            repaired_sha,
        } => {
            let mut guard = state
                .0
                .lock()
                .map_err(|_| TauriError::internal("State lock poisoned"))?;
            let _ = guard.ensure_session_rehydrated(&session_id);
            if !guard.sessions.contains_key(&session_id) {
                let _ = std::fs::remove_dir_all(&run_dir);
                return Err(TauriError::not_found("Session not found"));
            }
            let wav_handle = guard.registry.register(&out_wav)?;
            Ok(serde_json::json!({
                "runId": run_id,
                "status": "filled",
                "startS": safe_start_s,
                "gapMs": safe_gap_ms,
                "startFrame": start_frame,
                "endFrame": end_frame,
                "repairedFrames": end_frame.saturating_sub(start_frame),
                "sampleRate": rate,
                "sourceSha256": source_sha,
                "repairedSha256": repaired_sha,
                "repairedWavUrl": wav_handle,
                "unaffectedPreserved": true,
                "message": "Repaired explicit loss interval locally; outside samples preserved bit-identically.",
            }))
        }
        GapOutcome::Declined {
            start_frame,
            end_frame,
            safe_start_s,
            safe_gap_ms,
            rate,
            source_sha,
            message,
        } => {
            let _ = std::fs::remove_dir_all(&run_dir);
            Ok(serde_json::json!({
                "runId": run_id,
                "status": "declined",
                "startS": safe_start_s,
                "gapMs": safe_gap_ms,
                "startFrame": start_frame,
                "endFrame": end_frame,
                "repairedFrames": 0,
                "sampleRate": rate,
                "sourceSha256": source_sha,
                "repairedSha256": serde_json::Value::Null,
                "repairedWavUrl": serde_json::Value::Null,
                "unaffectedPreserved": true,
                "message": message,
            }))
        }
    }
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn render_variants(
    session_id: String,
    selection: String,
    cues_run_id: Option<String>,
    dry_approved: bool,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !dry_approved {
        return Err(TauriError::invalid(
            "Stage 4 variants require passing the 5/5 human dry listening check first.",
        ));
    }
    let (source_wav, cues_path, work_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (_dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (rec.source_wav.clone(), cues, rec.work_dir.clone())
    };
    let out_dir = work_dir.join("variants").join(next_uid("var"));
    let out_dir_bg = out_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Variant render cancelled."));
        }
        let manifest = qa::export_guitar_variants(
            &source_wav,
            &cues_path,
            &out_dir_bg,
            &selection,
            DryReviewStatus::ApprovedByHuman,
        )
        .map_err(|e| TauriError::invalid(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Variant render cancelled."));
        }
        Ok(manifest)
    })
    .await;

    let mut manifest = match bg_res {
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
    if let Some(exports) = manifest.get_mut("exports").and_then(|v| v.as_array_mut()) {
        for item in exports {
            if let Some(file_rel) = item.get("file").and_then(|v| v.as_str()).map(str::to_owned) {
                let candidate = out_dir.join(&file_rel);
                if let Ok(handle) = guard.registry.register(&candidate) {
                    if let Some(obj) = item.as_object_mut() {
                        obj.insert("url".into(), serde_json::Value::String(handle));
                    }
                }
            }
        }
    }
    Ok(manifest)
}
