// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tauri 2 IPC commands for WAV import, layer analysis, Stage 1/2 dry rendering,
//! post-dry room/mic pipeline execution, gap repair, technical reporting, and DAW interchange.

use super::*;
use vectracraft_mono::{
    book_priors::{AcousticHdrSolidPipeline, HdrSolidGradingControls, CATALOG_204},
    capture::DryReviewStatus,
    daw_bridge::{
        export_for_editor_protected, markers_from_performance, vector_stem_tracks_from_cached,
        EditorTarget, ExportBitDepth, InterchangeExportRequest, StemTrack,
    },
    edge, gap,
    pipeline::{
        run_post_dry_pipeline, write_wav_f32_atomic_with_hash, PluginSlotConfig,
        PostDryPipelineConfig,
    },
    region_edit::{apply_dry_region_edit, DryRegionEdit},
    reperform::{measure_spectral_summary, NoteEditPatch, VoicingControls},
    report_export,
    session_ledger::DryRevisionMeta,
    shape_profile, technical_report, workspace,
};

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn import_wav(
    file_name: String,
    wav_bytes: Vec<u8>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if wav_bytes.len() < 44 || wav_bytes.len() > MAX_UPLOAD_WAV_BYTES {
        return Err(TauriError::invalid(
            "WAV payload must be between 44 bytes and 256 MiB.",
        ));
    }
    if &wav_bytes[0..4] != b"RIFF" || &wav_bytes[8..12] != b"WAVE" {
        return Err(TauriError::invalid(
            "Uploaded file is not a valid RIFF/WAVE audio file.",
        ));
    }
    let display_name = sanitize_display_filename(&file_name);
    let session_id = next_uid("upload");

    let workspace_root = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.registry.workspace_root().to_path_buf()
    };
    let work_dir = workspace_root.join(&session_id);
    let verify_dir = work_dir.join("verify");
    let source_wav = work_dir.join("source.wav");
    let dry_wav = verify_dir.join("dry-candidate.wav");
    let cues_json = verify_dir.join("cues.json");

    let (w_bg, v_bg, s_bg, c_bg) = (
        work_dir.clone(),
        verify_dir.clone(),
        source_wav.clone(),
        cues_json.clone(),
    );

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        ensure_private_dir(&w_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        write_private_file(&s_bg, &wav_bytes, true)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            let _ = std::fs::remove_dir_all(&w_bg);
            return Err(TauriError::cancelled("WAV import cancelled."));
        }
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let default_src = studio_catalog::default_unspecified_source_index(&sources);
        if let Err(err) = qa::verify_for_source(&s_bg, &v_bg, Some(default_src)) {
            let _ = std::fs::remove_dir_all(&w_bg);
            return Err(TauriError::invalid(format!(
                "Rust analysis rejected uploaded WAV: {}",
                sanitize_tauri_error(err)
            )));
        }
        if is_job_cancelled(&cancel) {
            let _ = std::fs::remove_dir_all(&w_bg);
            return Err(TauriError::cancelled("WAV import cancelled."));
        }
        let verification: serde_json::Value = serde_json::from_reader(
            std::fs::File::open(v_bg.join("verification.json"))
                .map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        let cues: serde_json::Value = serde_json::from_reader(
            std::fs::File::open(&c_bg).map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((verification, cues))
    })
    .await;

    let (verification, cues) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&work_dir);
            return Err(e);
        }
    };

    let rec = new_tauri_session_record(
        session_id,
        display_name,
        false,
        source_wav,
        verify_dir,
        work_dir,
        dry_wav,
        cues_json,
    );
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let payload = build_session_payload(&rec, verification, cues, &mut guard.registry)?;
    guard.insert_session(rec)?;
    Ok(payload)
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn get_reference_shape(
    session_id: String,
    source_index: usize,
    cues_run_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (source_wav, cues_path) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (_dry, cues_path) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (rec.source_wav.clone(), cues_path)
    };
    let (spec, samples) =
        qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
    let perf: Performance = serde_json::from_reader(
        std::fs::File::open(&cues_path).map_err(|e| TauriError::internal(e.to_string()))?,
    )
    .map_err(|e| TauriError::internal(e.to_string()))?;
    perf.validate_source_free_packet().map_err(|e| {
        TauriError::invalid(format!("Cue packet failed source-free validation: {e}"))
    })?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let selected = studio_catalog::get_validated_source(&sources, source_index)
        .map_err(TauriError::invalid)?;
    let shape =
        shape_profile::extract_reference_shape(&samples, spec.sample_rate, &perf, Some(selected))
            .map_err(|e| TauriError::internal(e.to_string()))?;
    serde_json::to_value(shape).map_err(|e| TauriError::internal(e.to_string()))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn analyze_layers(
    session_id: String,
    start_s: f64,
    end_s: f64,
    faint_ridges: bool,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !start_s.is_finite() || !end_s.is_finite() {
        return Err(TauriError::invalid(
            "start_s and end_s must be finite numbers.",
        ));
    }
    let run_id = next_uid("lay");
    let (source_wav, layer_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        (
            rec.source_wav.clone(),
            rec.work_dir.join("layers").join(&run_id),
        )
    };
    let layer_dir_bg = layer_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        ensure_private_dir(&layer_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;

        let (spec, full) =
            qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if spec.channels != 1 {
            return Err(TauriError::invalid("Expected mono WAV for layer analysis"));
        }
        let rate = spec.sample_rate;
        let (s0, s1) = resolve_layer_analysis_window(full.len(), rate, start_s, end_s)?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Layer analysis cancelled."));
        }
        let slice = &full[s0..s1];
        let packet = edge::analyze(
            slice,
            rate,
            edge::Options {
                faint: faint_ridges,
                ..Default::default()
            },
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Layer analysis cancelled."));
        }
        let rendered =
            workspace::render(&packet, 734).map_err(|e| TauriError::internal(e.to_string()))?;
        let raw_gain = rendered.headroom(&[]);
        let gain = if raw_gain.is_finite() && raw_gain > 0.0 {
            raw_gain
        } else {
            1.0
        };

        let stem_specs: [(&str, &str, &str, &str); 4] = [
            (
                "pitch",
                "pitch",
                "Pitch",
                "Tracked tonal fundamentals & harmonic contour",
            ),
            (
                "ring",
                "ringing",
                "Ringing",
                "Sustained body resonance and decay tail",
            ),
            (
                "texture",
                "texture",
                "Texture",
                "Broadband surface & residual articulation",
            ),
            (
                "accent",
                "breath_accent",
                "Breath / Accent",
                "Attack transients & breath bursts",
            ),
        ];
        let mut written_stems = Vec::with_capacity(4);
        for ((file_slug, id, label, desc), stem) in stem_specs.iter().zip(&rendered.stems) {
            let out_wav = layer_dir_bg.join(format!("{file_slug}.wav"));
            let scaled: Vec<f32> = stem
                .iter()
                .map(|v| {
                    let s = v * gain;
                    if s.is_finite() {
                        s
                    } else {
                        0.0
                    }
                })
                .collect();
            write_wav_f32_atomic_with_hash(&out_wav, rate, &scaled)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            written_stems.push((*id, *label, *desc, out_wav));
        }
        let mix: Vec<f32> = rendered
            .mix(&Default::default())
            .map_err(|e| TauriError::internal(e.to_string()))?
            .into_iter()
            .map(|v| {
                let s = v * gain;
                if s.is_finite() {
                    s
                } else {
                    0.0
                }
            })
            .collect();
        let mix_wav = layer_dir_bg.join("mix.wav");
        write_wav_f32_atomic_with_hash(&mix_wav, rate, &mix)
            .map_err(|e| TauriError::internal(e.to_string()))?;

        let analysis_json_path = layer_dir_bg.join("analysis.json");
        let analysis_bytes =
            serde_json::to_vec_pretty(&packet).map_err(|e| TauriError::internal(e.to_string()))?;
        report_export::atomic_write_bytes(&analysis_json_path, &analysis_bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((
            s0 as f64 / rate as f64,
            s1 as f64 / rate as f64,
            written_stems,
            mix_wav,
            analysis_json_path,
        ))
    })
    .await;

    let (actual_start, actual_end, written_stems, mix_wav, analysis_json_path) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&layer_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let mut stems = Vec::with_capacity(4);
    for (id, label, desc, out_wav) in written_stems {
        let h = guard.registry.register(&out_wav)?;
        stems.push(serde_json::json!({
            "id": id,
            "label": label,
            "description": desc,
            "url": h,
        }));
    }
    let mix_handle = guard.registry.register(&mix_wav)?;
    let analysis_handle = guard.registry.register(&analysis_json_path)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "startS": actual_start,
        "endS": actual_end,
        "faintRidges": faint_ridges,
        "mixUrl": mix_handle,
        "analysisJsonUrl": analysis_handle,
        "stems": stems,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `patches`, `cuesRunId`, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn render_cues(
    session_id: String,
    patches: Vec<NoteEditPatch>,
    cues_run_id: Option<String>,
    source_index: Option<usize>,
    voicing: Option<serde_json::Value>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (base_cues_path, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec.check_expected_head_generation(expected_head_generation)?;
        let (_dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (cues, rec.work_dir.clone())
    };

    let run_id = next_uid("cues");
    let run_dir = work_dir.join("cues-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    let parent_run_id =
        RevisionLedger::normalize_run_id(cues_run_id.as_deref()).map(str::to_string);
    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let perf: Performance = serde_json::from_reader(
            std::fs::File::open(&base_cues_path)
                .map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::invalid(e.to_string()))?;
        perf.validate_source_free_packet()
            .map_err(|e| TauriError::invalid(format!("Base cue packet failed source-free validation: {e}")))?;
        let ev_sha = perf
            .evidence_sha256()
            .map_err(|e| TauriError::invalid(format!("Failed to compute Stage-1 evidence digest: {e}")))?;

        let mut instr = match load_sibling_render_instructions(&base_cues_path) {
            Some(existing) if existing.parent_evidence_sha256 == ev_sha => existing,
            _ => reperform::DryRenderInstructions::new(ev_sha.clone()),
        };
        for patch in patches {
            instr
                .upsert_patch(&perf, patch)
                .map_err(|e| TauriError::invalid(e.to_string()))?;
        }
        if !instr.is_empty() {
            instr
                .validate_for(&perf, Some(&ev_sha))
                .map_err(|e| TauriError::invalid(e.to_string()))?;
        }

        let voicing_ctrl: VoicingControls = match voicing {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid voicing payload: {e}")))?,
            _ => VoicingControls::default(),
        };

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Cue render cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let immutable_cues_path = run_dir_bg.join("cues.json");
        let instr_out_path = run_dir_bg.join("render_instructions.json");
        let dry_out_path = run_dir_bg.join("dry.wav");
        let cues_bytes =
            serde_json::to_vec_pretty(&perf).map_err(|e| TauriError::internal(e.to_string()))?;
        report_export::atomic_write_bytes(&immutable_cues_path, &cues_bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        let instr_sha = if !instr.is_empty() {
            let instr_bytes = serde_json::to_vec_pretty(&instr)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            report_export::atomic_write_bytes(&instr_out_path, &instr_bytes)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            Some(digest::sha256(&instr_bytes))
        } else {
            None
        };

        let instr_ref = (!instr.is_empty()).then_some(&instr);
        let dry_sha = if let Some(src_idx) = source_index {
            let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
            let source = studio_catalog::get_validated_source(&sources, src_idx)
                .map_err(TauriError::invalid)?;
            if reperform::source_analysis_capability(source)
                == reperform::SourceAnalysisCapability::Unsupported
            {
                return Err(TauriError::invalid(format!(
                    "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                    source.name, source.id
                )));
            }
            let samples = perf
                .synthesize_dry_with_instructions(source, &voicing_ctrl, instr_ref, None)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            write_wav_f32_atomic_with_hash(&dry_out_path, perf.rate(), &samples)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256
        } else {
            let mut ephemeral = perf.clone();
            if !instr.is_empty() {
                ephemeral
                    .apply_note_patches(&instr.note_patches)
                    .map_err(|e| TauriError::invalid(e.to_string()))?;
            }
            ephemeral
                .write_dry_wav(&dry_out_path)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            sha256_file(&dry_out_path)?
        };
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Cue render cancelled."));
        }
        let cues_sha = digest::sha256(&cues_bytes);
        let notes = perf.summarize_notes_with_context(&voicing_ctrl, instr_ref);
        Ok((
            dry_out_path,
            immutable_cues_path,
            instr_sha.is_some().then_some(instr_out_path),
            dry_sha,
            cues_sha,
            instr_sha,
            notes,
        ))
    })
    .await;

    let (dry_out_path, immutable_cues_path, instr_path_opt, dry_sha, cues_sha, instr_sha, notes) =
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
    let head_gen = {
        let rec = guard
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Err(err) = rec.check_expected_head_generation(expected_head_generation) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        let rollback = rec.rollback_point();
        rec.sync_retained_pins(retained_run_ids);
        rec.record_cues_run_with_meta(
            run_id.clone(),
            dry_out_path.clone(),
            immutable_cues_path.clone(),
            DryRevisionMeta {
                parent_run_id,
                stage1_base_run_id: Some(run_id.clone()),
                is_stage2_edit: false,
                source_index,
                label: Some("Patched Cue Render".into()),
            },
        );
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        rec.head_generation()
    };
    let dry_handle = guard.registry.register(&dry_out_path)?;
    let cues_handle = guard.registry.register(&immutable_cues_path)?;
    let instr_handle = match instr_path_opt {
        Some(ref p) => Some(guard.registry.register(p)?),
        None => None,
    };

    Ok(serde_json::json!({
        "runId": run_id,
        "dryWavUrl": dry_handle,
        "cuesJsonUrl": cues_handle,
        "renderInstructionsJsonUrl": instr_handle,
        "drySha256": dry_sha,
        "cuesSha256": cues_sha,
        "renderInstructionsSha256": instr_sha,
        "headGeneration": head_gen,
        "notes": notes,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `sourceIndex`, `cuesRunId`, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn regenerate_source(
    session_id: String,
    source_index: usize,
    cues_run_id: Option<String>,
    voicing: Option<serde_json::Value>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (cues_path, source_wav, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec.check_expected_head_generation(expected_head_generation)?;
        let (_dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (cues, rec.source_wav.clone(), rec.work_dir.clone())
    };

    let run_id = next_uid("src");
    let run_dir = work_dir.join("source-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();
    let cues_path_bg = cues_path.clone();
    let source_wav_bg = source_wav.clone();
    let parent_run_id =
        RevisionLedger::normalize_run_id(cues_run_id.as_deref()).map(str::to_string);

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Source regeneration cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_cues = run_dir_bg.join("cues-source.json");
        let prep = qa::prepare_or_reuse_source_performance(
            &source_wav_bg,
            source_index,
            &out_cues,
            Some(&cues_path_bg),
            false,
        )
        .map_err(|e| TauriError::invalid(e.to_string()))?;

        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let source = sources
            .get(prep.source_index)
            .ok_or_else(|| TauriError::internal("Source catalog is empty."))?;
        let voicing_ctrl: VoicingControls = match voicing {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid voicing payload: {e}")))?,
            _ => VoicingControls::default(),
        };

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Source regeneration cancelled."));
        }
        let samples = prep
            .performance
            .synthesize_dry_for_source_with_voicing(source, &voicing_ctrl)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Source regeneration cancelled."));
        }
        let spectral = measure_spectral_summary(&samples, prep.performance.rate());

        let out_wav = run_dir_bg.join("dry-source.wav");
        let sha = write_wav_f32_atomic_with_hash(&out_wav, prep.performance.rate(), &samples)
            .map_err(|e| TauriError::internal(e.to_string()))?
            .sha256;

        Ok((
            out_wav,
            prep.effective_cues_path,
            sha,
            prep.cues_sha256,
            prep.reused_existing,
            prep.capability,
            prep.source_index,
            source.id.clone(),
            source.name.clone(),
            source.regen_model.model_id.clone(),
            source.regen_model.model_label.clone(),
            samples.len(),
            prep.performance.rate(),
            prep.performance.notes().len(),
            spectral,
            voicing_ctrl,
        ))
    })
    .await;

    let (
        out_wav,
        effective_cues_path,
        sha,
        cues_sha,
        evidence_reused,
        cap,
        idx,
        source_id,
        source_name,
        model_id,
        model_label,
        sample_len,
        sample_rate,
        note_count,
        spectral,
        voicing_ctrl,
    ) = match bg_res {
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
    let head_gen = {
        let rec = guard
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Err(err) = rec.check_expected_head_generation(expected_head_generation) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        let rollback = rec.rollback_point();
        rec.sync_retained_pins(retained_run_ids);
        rec.record_cues_run_with_meta(
            run_id.clone(),
            out_wav.clone(),
            effective_cues_path.clone(),
            DryRevisionMeta {
                parent_run_id,
                stage1_base_run_id: Some(run_id.clone()),
                is_stage2_edit: false,
                source_index: Some(idx),
                label: Some(format!("Stage 1 Dry ({source_name})")),
            },
        );
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        rec.head_generation()
    };
    let wav_handle = guard.registry.register(&out_wav)?;
    let cues_handle = guard.registry.register(&effective_cues_path)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "drySha256": sha,
        "cuesSha256": cues_sha,
        "evidenceReused": evidence_reused,
        "analysisCapability": cap,
        "analyzerUsed": cap.analyzer_label(),
        "headGeneration": head_gen,
        "sourceIndex": idx,
        "sourceId": source_id,
        "sourceName": source_name,
        "regenModelId": model_id,
        "regenModelLabel": model_label,
        "samples": sample_len,
        "sampleRate": sample_rate,
        "noteCount": note_count,
        "spectral": spectral,
        "dryWavUrl": wav_handle,
        "cuesJsonUrl": cues_handle,
        "voicing": voicing_ctrl,
        "original_audio_opened": false,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `edit`, `sourceIndex`, CAS guards, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn dry_region_edit(
    session_id: String,
    edit: serde_json::Value,
    source_index: usize,
    voicing: Option<serde_json::Value>,
    cues_run_id: Option<String>,
    expected_current_dry_run_id: Option<String>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    commit: bool,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (dry_path, cues_path, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if commit {
            rec.check_expected_head_generation(expected_head_generation)?;
            rec.check_expected_active_dry(expected_current_dry_run_id.as_deref())?;
        }
        let (dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (dry, cues, rec.work_dir.clone())
    };

    let run_id = next_uid("reg");
    let run_dir = work_dir.join("region-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();
    let cues_path_bg = cues_path.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, cached_dry) =
            qa::read_audio(&dry_path).map_err(|e| TauriError::internal(e.to_string()))?;
        let perf: Performance = serde_json::from_reader(
            std::fs::File::open(&cues_path_bg).map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        perf.validate_source_free_packet().map_err(|e| {
            TauriError::invalid(format!("Cue packet failed source-free validation: {e}"))
        })?;
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let source = studio_catalog::get_validated_source(&sources, source_index)
            .map_err(TauriError::invalid)?;
        let voicing_ctrl: VoicingControls = match voicing {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid voicing payload: {e}")))?,
            _ => VoicingControls::default(),
        };
        let parsed_edit: DryRegionEdit =
            serde_json::from_value(edit).map_err(|e| TauriError::invalid(e.to_string()))?;

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Stage 2 region edit cancelled."));
        }
        let res = apply_dry_region_edit(&cached_dry, &perf, source, &voicing_ctrl, &parsed_edit)
            .map_err(|e| TauriError::invalid(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Stage 2 region edit cancelled."));
        }

        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_edited = run_dir_bg.join("edited-dry.wav");
        let out_before = run_dir_bg.join("before-slice.wav");
        let out_after = run_dir_bg.join("after-slice.wav");

        let edited_sha =
            write_wav_f32_atomic_with_hash(&out_edited, spec.sample_rate, &res.edited_dry)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let before_sha =
            write_wav_f32_atomic_with_hash(&out_before, spec.sample_rate, &res.before_slice)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let after_sha =
            write_wav_f32_atomic_with_hash(&out_after, spec.sample_rate, &res.after_slice)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let spectral = measure_spectral_summary(&res.edited_dry, spec.sample_rate);
        Ok((
            out_edited,
            out_before,
            out_after,
            edited_sha,
            before_sha,
            after_sha,
            res,
            spec.sample_rate,
            spectral,
        ))
    })
    .await;

    let (
        out_edited,
        out_before,
        out_after,
        edited_sha,
        before_sha,
        after_sha,
        res,
        sample_rate,
        spectral,
    ) = match bg_res {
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
    let head_gen = if commit {
        let rec = guard
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Err(err) = rec.check_expected_head_generation(expected_head_generation) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        if let Err(err) = rec.check_expected_active_dry(expected_current_dry_run_id.as_deref()) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        let parent_id = RevisionLedger::normalize_run_id(cues_run_id.as_deref())
            .or_else(|| rec.active_dry_run_id())
            .map(str::to_string);
        let stage1_base = parent_id
            .as_deref()
            .and_then(|pid| rec.dry_run_meta(Some(pid)))
            .and_then(|m| m.stage1_base_run_id.clone())
            .or_else(|| parent_id.clone());
        let rollback = rec.rollback_point();
        rec.sync_retained_pins(retained_run_ids);
        rec.record_cues_run_with_meta(
            run_id.clone(),
            out_edited.clone(),
            cues_path,
            DryRevisionMeta {
                parent_run_id: parent_id,
                stage1_base_run_id: stage1_base,
                is_stage2_edit: true,
                source_index: Some(source_index),
                label: Some("Stage 2 Surgical Dry Edit".into()),
            },
        );
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        Some(rec.head_generation())
    } else {
        guard.sessions.get(&session_id).map(|r| r.head_generation())
    };
    let edited_handle = guard.registry.register(&out_edited)?;
    let before_handle = guard.registry.register(&out_before)?;
    let after_handle = guard.registry.register(&out_after)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "committed": commit,
        "headGeneration": head_gen,
        "editedWavUrl": edited_handle,
        "beforeSliceUrl": before_handle,
        "afterSliceUrl": after_handle,
        "edited_sha256": edited_sha,
        "before_slice_sha256": before_sha,
        "after_slice_sha256": after_sha,
        "start_sample": res.start_sample,
        "end_sample": res.end_sample,
        "crossfade_samples": res.crossfade_samples,
        "affected_notes": res.affected_notes,
        "effective_action": res.effective_action,
        "unresolved_note": res.unresolved_note,
        "outside_bit_identical": res.outside_bit_identical,
        "original_audio_opened": false,
        "sample_rate": sample_rate,
        "samples": res.edited_dry.len(),
        "spectral": spectral,
    }))
}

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
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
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
    let wav_handle = guard.registry.register(&out_wav)?;
    if let Some(rec) = guard.sessions.get_mut(&session_id) {
        let rollback = rec.rollback_point();
        rec.record_pipeline_run(run_id.clone(), cues_run_id.as_deref(), out_wav);
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
    }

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
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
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
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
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
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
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
    if let Some(rec) = guard.sessions.get_mut(&session_id) {
        let rollback = rec.rollback_point();
        rec.record_report_run(report_id.clone(), report_json);
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&report_dir);
            return Err(err.into());
        }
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
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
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
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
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
