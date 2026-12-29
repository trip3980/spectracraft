// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tauri 2 IPC commands for settings, updates, scoped media handles, session revision restore,
//! vector slider mixing, external clean-room sampler mounting, Equal-Depth re-recording,
//! and lossless compound vector layer flatten/unflatten.

use super::*;
use std::path::Component;
use vectracraft_mono::{
    book_priors::{
        AcousticHdrSolidPipeline, HdrSolidGradingControls, RealtimeSliderParams, SoloVectorStem,
        CATALOG_204,
    },
    equal_depth_canvas::{
        apply_dynamic_velocity_blend, build_locked_two_take_ab_wav_24bit, read_universal_wav,
        rerecord_to_equal_depth_studio_canvas, stream_full_mix_archival_spliced_master,
        EqualDepthConfig, UniversalWav,
    },
    ingest_router::{route_incoming_audio_asset, IngestPolicy},
    pipeline::write_wav_f32_atomic_with_hash,
    report_export,
    settings_store::{SettingsSnapshot, VectraCraftSettings},
    soft_track_rerecorder::rerecord_soft_track_to_24bit_headroom,
    update_manager,
};

#[cfg_attr(feature = "tauri-native", tauri::command)]
pub(crate) fn get_settings(state: State<'_, ManagedAppState>) -> SettingsSnapshot {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    vectracraft_mono::settings_store::load_settings(dir.as_deref())
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn save_settings(
    settings: VectraCraftSettings,
    state: State<'_, ManagedAppState>,
) -> Result<SettingsSnapshot, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    vectracraft_mono::settings_store::save_settings(dir.as_deref(), settings)
        .map_err(|e| TauriError::internal(e.to_string()))
}

#[cfg_attr(feature = "tauri-native", tauri::command)]
pub(crate) fn reset_settings(
    state: State<'_, ManagedAppState>,
) -> Result<SettingsSnapshot, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    vectracraft_mono::settings_store::reset_settings(dir.as_deref())
        .map_err(|e| TauriError::internal(e.to_string()))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn check_updates(
    online: bool,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let report = update_manager::run_update_check(&root, dir.as_deref(), online);
    serde_json::to_value(report).map_err(|e| TauriError::internal(e.to_string()))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn run_update_action(
    action: String,
    notice_id: String,
    target: String,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let tgt = target.trim();
    let tgt_opt = if tgt.is_empty() { None } else { Some(tgt) };
    let res = match action.trim() {
        "not_now" => update_manager::apply_not_now(dir.as_deref(), &notice_id),
        "download_later" | "update_now" if cfg!(any(target_os = "ios", target_os = "android")) => {
            return Err(TauriError::invalid(
                "In-app source updates are disabled on iOS and Android; update VectraCraft through your device app store or sideloaded release package.",
            ));
        }
        "download_later" => update_manager::apply_download_later(&root, dir.as_deref(), tgt_opt),
        "update_now" => update_manager::apply_update_now(&root, dir.as_deref(), tgt_opt),
        other => {
            return Err(TauriError::invalid(format!(
                "Unsupported update action '{other}'"
            )));
        }
    }
    .map_err(|e| TauriError::internal(e.to_string()))?;
    serde_json::to_value(res).map_err(|e| TauriError::internal(e.to_string()))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn read_scoped_media(
    handle: String,
    state: State<'_, ManagedAppState>,
) -> Result<Vec<u8>, TauriError> {
    let path = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.registry.resolve(&handle)?
    };
    let meta = std::fs::metadata(&path)
        .map_err(|_| TauriError::not_found("Unable to inspect scoped media artifact."))?;
    if !meta.is_file() {
        return Err(TauriError::invalid(
            "Scoped media handle must reference a regular file.",
        ));
    }
    if meta.len() > MAX_SCOPED_READ_BYTES {
        return Err(TauriError::invalid(
            "Scoped media artifact exceeds maximum allowed IPC read size (256 MiB).",
        ));
    }
    std::fs::read(&path).map_err(|_| TauriError::not_found("Unable to read scoped media artifact."))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn get_help_doc(doc_id: String) -> Result<serde_json::Value, TauriError> {
    let (title, rel_path) = match doc_id.trim() {
        "help" | "user-guide" => ("VectraCraft User Guide & Studio Reference", "docs/HELP.md"),
        "about" => ("About VectraCraft", "docs/ABOUT.md"),
        "spec" | "math-spec" => ("VectraCraft Math Spec (Laws 1–49)", "docs/MATH_SPEC.md"),
        "whitepaper" => (
            "VectraCraft Unified Master White Paper (Volumes I–VIII, Laws 1–70)",
            "WHITEPAPER.md",
        ),
        "bible" | "agents" => ("VectraCraft Governance & Rules", ".agents/AGENTS.md"),
        "state" => ("VectraCraft Verification State", "STATE.json"),
        "readme" => ("VectraCraft README", "README.md"),
        "craft-libs" => ("craft-libs Maintenance", "CRAFT_LIBS_MAINTENANCE.md"),
        "design-contract" => (
            "VectraCraft Design Contract",
            "vectracraft-mono/DESIGN-CONTRACT.md",
        ),
        "platform" => ("Cross-Platform & Mobile Guide", "PLATFORM.md"),
        "plugin" => ("Post-Capture Plugin Guide", "PLUGIN_ARCHITECTURE.md"),
        "audio-integration" => (
            "VectraCraft Native Audio & Workspace Map",
            "docs/CARBON_WORKSPACE_MAP.md",
        ),
        _ => return Err(TauriError::not_found("Unknown help document ID.")),
    };
    let candidate = Path::new(rel_path);
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(TauriError::invalid("Invalid document path."));
    }
    let content = std::env::current_dir()
        .ok()
        .and_then(|cwd| std::fs::canonicalize(&cwd).ok())
        .and_then(|root| {
            let full = std::fs::canonicalize(root.join(candidate)).ok()?;
            if full.starts_with(&root) && full.is_file() {
                std::fs::read_to_string(full).ok()
            } else {
                None
            }
        })
        .unwrap_or_else(|| {
            format!(
                "# {title}\n\nDocument `{rel_path}` is bundled with the VectraCraft repository."
            )
        });
    Ok(serde_json::json!({
        "id": doc_id.trim(),
        "title": title,
        "path": rel_path,
        "content": content,
    }))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn activate_dry_revision(
    session_id: String,
    cues_run_id: Option<String>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    pinned_run_ids: Option<Vec<String>>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let rec = guard
        .sessions
        .get_mut(&session_id)
        .ok_or_else(|| TauriError::not_found("Session not found"))?;
    let (dry_path, _cues_path) = rec.activate_dry_revision(
        cues_run_id.as_deref(),
        expected_head_generation,
        retained_run_ids.or(pinned_run_ids),
    )?;
    let dry_sha = sha256_file(&dry_path).ok();
    Ok(serde_json::json!({
        "ok": true,
        "activeDryRunId": rec.active_dry_run_id(),
        "drySha256": dry_sha,
        "headGeneration": rec.head_generation(),
    }))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn restore_session(
    session_id: String,
    dry_run_id: Option<String>,
    stage1_base_run_id: Option<String>,
    activate: Option<bool>,
    expected_head_generation: Option<u64>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let should_activate = activate.unwrap_or(false);

    // Phase 1: Brief lock to resolve target revision paths without mutating state or doing disk I/O.
    let prepared = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec.prepare_restore(
            dry_run_id.as_deref(),
            stage1_base_run_id.as_deref(),
            should_activate,
            expected_head_generation,
        )?
    };

    // Phase 2: Validate WAV headers/samples, cue-sheet schema/source-free rules, and verification.json off-lock.
    let validated = spawn_blocking_worker(move || prepared.validate_on_disk(true))
        .await
        .map_err(|e| {
            TauriError::internal(format!("Session restore validation worker failed: {e}"))
        })??;

    // Phase 3: Re-acquire lock, re-verify generation, commit & persist manifest with rollback on failure.
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let state_ref = &mut *guard;
    let restored = {
        let rec_mut = state_ref
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec_mut.commit_restore(&validated)?
    };

    let stage1_base_json =
        if let Some((base_id, base_dry_path, base_cues_path, base_dry_sha, base_cues_sha)) =
            validated.stage1_base_digests
        {
            let base_dry_handle = state_ref.registry.register(&base_dry_path)?;
            let base_cues_handle = state_ref.registry.register(&base_cues_path)?;
            Some(serde_json::json!({
                "runId": base_id,
                "dryWavUrl": base_dry_handle,
                "cuesJsonUrl": base_cues_handle,
                "drySha256": base_dry_sha,
                "cuesSha256": base_cues_sha,
            }))
        } else {
            None
        };

    let verification = validated
        .verification_json
        .unwrap_or_else(|| serde_json::json!({}));
    let cues = validated.cues_json_value;

    let rec_ro = state_ref
        .sessions
        .get(&session_id)
        .ok_or_else(|| TauriError::not_found("Session not found"))?;
    let mut payload = build_session_payload_for_revision(
        rec_ro,
        RevisionPayloadSpec {
            verification,
            cues,
            dry_wav_path: &restored.dry_wav,
            cues_json_path: &restored.cues_json,
            active_dry_run_id: restored.active_dry_run_id,
            stage1_base: stage1_base_json,
        },
        &mut state_ref.registry,
    )?;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("restored".into(), serde_json::json!(true));
    }
    Ok(payload)
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn cancel_job(
    job_id: String,
    state: State<'_, ManagedAppState>,
) -> Result<bool, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let clean = job_id.trim();
    if clean.is_empty() {
        return Ok(false);
    }
    guard.record_cancelled_job(clean.to_string());
    Ok(true)
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn get_take_measurement(
    session_id: String,
    take: String,
    cues_run_id: Option<String>,
    pipeline_run_id: Option<String>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let target_wav = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        match take.trim().to_ascii_lowercase().as_str() {
            "original" => rec.source_wav.clone(),
            "dry" | "regenerated" => {
                let (dry_path, _cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
                dry_path
            }
            "capture" | "captured" => {
                let resolved = if cues_run_id.is_some() {
                    rec.resolve_pipeline_run_for_dry(
                        pipeline_run_id.as_deref(),
                        cues_run_id.as_deref(),
                    )?
                } else {
                    rec.resolve_pipeline_run(pipeline_run_id.as_deref())?
                };
                resolved.ok_or_else(|| {
                    TauriError::not_found("No rendered capture take available yet.")
                })?
            }
            other => {
                return Err(TauriError::invalid(format!(
                    "Unsupported take '{other}' (expected original, dry, or capture)."
                )));
            }
        }
    };

    run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Measurement cancelled."));
        }
        let (spec, samples) =
            qa::read_audio(&target_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if !(8_000..=384_000).contains(&spec.sample_rate) {
            return Err(TauriError::invalid(
                "Take audio sample rate must be within 8,000..=384,000 Hz.",
            ));
        }
        if samples.is_empty() {
            return Err(TauriError::invalid("Take audio contains zero frames."));
        }
        let sha = vectracraft_mono::app_session::sha256_f32_slice(&samples);
        let report = vectracraft_mono::metrics::compute_artifact_measurement(
            0,
            sha,
            &samples,
            spec.channels,
            spec.sample_rate,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        serde_json::to_value(&report).map_err(|e| TauriError::internal(e.to_string()))
    })
    .await
}

#[cfg_attr(feature = "tauri-native", tauri::command)]
pub(crate) fn get_book_priors_catalog() -> serde_json::Value {
    let items: Vec<serde_json::Value> = CATALOG_204
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            serde_json::json!({
                "index": idx,
                "id": p.id,
                "displayName": p.display_name,
                "family": format!("{:?}", p.family),
                "f0MinHz": p.f0_range_hz.0,
                "f0MaxHz": p.f0_range_hz.1,
            })
        })
        .collect();
    serde_json::json!({
        "count": items.len(),
        "priors": items,
    })
}

#[allow(clippy::too_many_arguments)]
#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn render_vector_slider_mix(
    session_id: String,
    cues_run_id: Option<String>,
    fullness_and_depth: f64,
    pluck_clarity: f64,
    floor_cleanliness: f64,
    solo_stem: Option<String>,
    book_prior_id: Option<String>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !fullness_and_depth.is_finite()
        || !pluck_clarity.is_finite()
        || !floor_cleanliness.is_finite()
    {
        return Err(TauriError::invalid(
            "Vector slider parameters must be finite numbers in [0.0, 1.0].",
        ));
    }
    let pro_solo = match solo_stem
        .as_deref()
        .unwrap_or("full_mix")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "full_mix" | "full" | "" => SoloVectorStem::FullMix,
        "pluck_detail" | "pluck" => SoloVectorStem::PluckDetail,
        "dry_strings" | "strings" => SoloVectorStem::DryStrings,
        "wooden_body" | "wood" => SoloVectorStem::WoodenBody,
        "stage_depth" | "stage" => SoloVectorStem::StageDepth,
        "removed_air" | "trash" => SoloVectorStem::RemovedAir,
        _ => {
            return Err(TauriError::invalid(
                "Unsupported soloStem (expected full_mix, pluck_detail, dry_strings, wooden_body, stage_depth, or removed_air).",
            ));
        }
    };
    let prior_idx = match book_prior_id.as_deref() {
        Some(raw) if !raw.trim().is_empty() => CATALOG_204
            .iter()
            .position(|p| p.id == raw.trim())
            .ok_or_else(|| TauriError::invalid("Unknown bookPriorId in CATALOG_204"))?,
        _ => 0,
    };
    let sliders = RealtimeSliderParams {
        fullness_and_depth_0_to_1: fullness_and_depth.clamp(0.0, 1.0),
        pluck_clarity_0_to_1: pluck_clarity.clamp(0.0, 1.0),
        floor_cleanliness_0_to_1: floor_cleanliness.clamp(0.0, 1.0),
        solo_removed_air: pro_solo == SoloVectorStem::RemovedAir,
        pro_solo_stem: pro_solo,
    };

    let (dry_wav, work_dir) = {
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

    let run_id = next_uid("vmix");
    let run_dir = work_dir.join("vector-slider-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, dry_samples) =
            qa::read_audio(&dry_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if spec.channels != 1 {
            return Err(TauriError::invalid(
                "Vector slider mix requires mono dry audio.",
            ));
        }
        if !(8_000..=384_000).contains(&spec.sample_rate) {
            return Err(TauriError::invalid(
                "Vector slider mix sample rate must be within 8,000..=384,000 Hz.",
            ));
        }
        if dry_samples.is_empty() {
            return Err(TauriError::invalid(
                "Vector slider mix requires non-empty dry audio.",
            ));
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Vector slider mix cancelled."));
        }
        let controls = HdrSolidGradingControls {
            max_waves_per_slice: 32,
            ..Default::default()
        };
        let prior = &CATALOG_204[prior_idx];
        let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &dry_samples,
            spec.sample_rate,
            prior,
            &[],
            &controls,
        );
        let mixed = AcousticHdrSolidPipeline::mix_realtime_from_stems(&stems, &sliders);
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Vector slider mix cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_wav = run_dir_bg.join("vector-mix.wav");
        let wav_info = write_wav_f32_atomic_with_hash(&out_wav, spec.sample_rate, &mixed)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((
            out_wav,
            wav_info.sha256,
            spec.sample_rate,
            mixed.len(),
            stems.telemetry,
            prior.id,
        ))
    })
    .await;

    let (out_wav, sha256, sample_rate, frames, telemetry, prior_id) = match bg_res {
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
    Ok(serde_json::json!({
        "runId": run_id,
        "bookPriorId": prior_id,
        "sampleRate": sample_rate,
        "frames": frames,
        "sha256": sha256,
        "wavUrl": wav_handle,
        "sliders": sliders,
        "telemetry": telemetry,
    }))
}

fn infer_layers_duration_ticks(layers: &[vc_codec::VectorCanvasLayer]) -> u64 {
    let mut max_end = 0_u64;
    for layer in layers {
        for tube in &layer.tonal_tubes {
            max_end = max_end.max(tube.end_tick);
        }
        for res in &layer.resonators {
            max_end = max_end.max(res.end_tick);
        }
        for tr in &layer.transients {
            max_end = max_end.max(tr.start_tick.saturating_add(tr.duration_ticks));
        }
    }
    if max_end == 0 {
        vc_codec::MASTER_TICKS_PER_SEC
    } else {
        max_end
    }
}

fn build_default_tauri_canvas_layers(cues_path: &Path) -> (Vec<vc_codec::VectorCanvasLayer>, u64) {
    let mut sr = 48_000_u32;
    let mut dur_s = 1.0_f64;
    let mut base_hz = 220.0_f64;
    if let Ok(file) = std::fs::File::open(cues_path) {
        if let Ok(perf) = serde_json::from_reader::<_, Performance>(file) {
            sr = perf.rate().clamp(8_000, 384_000);
            let raw_dur = perf.samples() as f64 / f64::from(sr);
            dur_s = if raw_dur.is_finite() {
                raw_dur.clamp(0.25, 600.0)
            } else {
                1.0
            };
            if let Some(first_note) = perf.notes().first() {
                if let Some(&hz0) = first_note.hz.first() {
                    let max_base_hz = (f64::from(sr) * 0.22).max(20.0);
                    if hz0.is_finite() && hz0 > 20.0 {
                        base_hz = hz0.clamp(20.0, max_base_hz);
                    }
                }
            }
        }
    }
    let nyquist_safe_hz = (f64::from(sr) * 0.45).max(80.0);
    let peq_hz = (base_hz * 2.0).clamp(40.0, nyquist_safe_hz);
    let resonator_hz = (base_hz * 0.9).clamp(80.0, nyquist_safe_hz.min(2_400.0)) as f32;
    let transient_hz = (base_hz * 4.0).clamp(400.0, nyquist_safe_hz.min(8_000.0)) as f32;

    let dur_ticks = ((dur_s * (vc_codec::MASTER_TICKS_PER_SEC as f64)).round() as u64)
        .max(vc_codec::MASTER_TICKS_PER_SEC / 4);
    let c0 = vc_codec::hz_to_cents(base_hz);
    let spine = vc_codec::SteffenSpline::from_points(&[
        (0, c0 as f32),
        (dur_ticks / 2, (c0 + 4.0) as f32),
        (dur_ticks, (c0 - 2.0) as f32),
    ]);
    let pan = vc_codec::SteffenSpline::constant(dur_ticks, 0.0);
    let make_layer = |layer_id: u32, amp_scale: f32, eq_db: f64| vc_codec::VectorCanvasLayer {
        layer_id,
        role_folder: 1,
        optional_brush_hint: Some(1),
        live_filters: vec![vc_codec::BiquadTransfer::peaking_eq(
            f64::from(sr),
            peq_hz,
            1.2,
            eq_db,
        )],
        live_filter_ref_sr: sr,
        tonal_tubes: vec![vc_codec::TonalTubePrimitive {
            spine_id: 101,
            start_tick: 0,
            end_tick: dur_ticks,
            pan_azimuth: pan.clone(),
            spine_cents: spine.clone(),
            partials: (1..=6_usize)
                .map(|h| vc_codec::PartialStroke {
                    freq_ratio: h as f32,
                    initial_phase_rad: 0.15 * (h as f32),
                    amp_lin: vc_codec::SteffenSpline::from_points(&[
                        (0, amp_scale / (h as f32)),
                        (dur_ticks, (amp_scale * 0.35) / (h as f32)),
                    ]),
                })
                .collect(),
        }],
        resonators: vec![vc_codec::ResonatorStroke {
            start_tick: 0,
            end_tick: dur_ticks,
            center_hz: resonator_hz,
            q_factor: 5.5,
            noise_stream_tag: 0x5C20_0000_u64 + u64::from(layer_id),
            amp_lin: vc_codec::SteffenSpline::constant(dur_ticks, 0.0015 * amp_scale),
        }],
        transients: vec![vc_codec::TransientStrokeAtom {
            start_tick: dur_ticks / 16,
            duration_ticks: (vc_codec::MASTER_TICKS_PER_SEC / 250).max(1),
            center_hz: transient_hz,
            bandwidth_q: 2.2,
            peak_amp: 0.03 * amp_scale,
            pan_azimuth: 0.0,
        }],
    };
    (
        vec![make_layer(1, 0.18, 2.5), make_layer(2, 0.09, -1.5)],
        dur_ticks,
    )
}

fn read_source_wav_into_universal(source_wav: &Path) -> Result<UniversalWav, TauriError> {
    let mut wav = read_universal_wav(source_wav, None).map_err(TauriError::invalid)?;
    if !(8_000..=384_000).contains(&wav.sample_rate) {
        return Err(TauriError::invalid(
            "Source WAV sample rate must be within 8,000..=384,000 Hz.",
        ));
    }
    let Some(first_len) = wav.ch_data.first().map(Vec::len) else {
        return Err(TauriError::invalid(
            "Source WAV contains zero audio channels.",
        ));
    };
    if first_len == 0 {
        return Err(TauriError::invalid(
            "Source WAV contains zero audio frames.",
        ));
    }
    if wav.ch_data.iter().any(|ch| ch.len() != first_len) {
        return Err(TauriError::invalid(
            "Source WAV channels have mismatched frame counts.",
        ));
    }
    for ch in &mut wav.ch_data {
        for s in ch.iter_mut() {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
    }
    if wav.ch_data.len() == 1 {
        let mono = wav.ch_data[0].clone();
        wav.ch_data.push(mono);
        wav.channels = 2;
    }
    Ok(wav)
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn mount_external_library(
    file_name: String,
    library_bytes: Vec<u8>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if library_bytes.is_empty() || library_bytes.len() > MAX_UPLOAD_WAV_BYTES {
        return Err(TauriError::invalid(
            "External library payload must be between 1 byte and 256 MiB.",
        ));
    }
    let safe_name = sanitize_display_filename(&file_name);
    let lower = safe_name.to_ascii_lowercase();
    if lower.ends_with(".dsproduct") {
        return Err(TauriError::invalid(
            "DRM-encrypted .dsproduct archives are refused by clean-room policy; mount open .sclib, .dslibrary, .dspreset, .sfz, or .nki libraries.",
        ));
    }
    let workspace_root = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.registry.workspace_root().to_path_buf()
    };
    let mount_id = next_uid("lib");
    let mount_dir = workspace_root.join("mounted-libs").join(&mount_id);
    ensure_private_dir(&mount_dir).map_err(|e| TauriError::internal(e.to_string()))?;
    let staged_path = mount_dir.join(&safe_name);
    write_private_file(&staged_path, &library_bytes, true)
        .map_err(|e| TauriError::internal(e.to_string()))?;

    let is_zip = lower.ends_with(".dslibrary")
        || lower.ends_with(".sclib")
        || (library_bytes.len() >= 4 && &library_bytes[0..4] == b"PK\x03\x04");
    if is_zip {
        let fd_before = vc_codec::count_open_file_descriptors();
        let zones = match vc_codec::mount_pkzip_dslibrary_zero_handle(&staged_path) {
            Ok(z) => z,
            Err(vc_codec::DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                let _ = std::fs::remove_dir_all(&mount_dir);
                return Err(TauriError::invalid(format!(
                    "Refused DRM-encrypted archive: {msg}"
                )));
            }
            Err(other) => {
                let _ = std::fs::remove_dir_all(&mount_dir);
                return Err(TauriError::invalid(format!(
                    "Zero-handle archive mount failed: {other:?}"
                )));
            }
        };
        let fd_after = vc_codec::count_open_file_descriptors();
        let retained_fds = fd_after.saturating_sub(fd_before);
        let zone_summaries: Vec<serde_json::Value> = zones
            .iter()
            .map(|z| {
                serde_json::json!({
                    "zoneId": z.zone_id,
                    "label": z.label,
                    "midiRoot": z.midi_root,
                    "loNote": z.midi_root,
                    "hiNote": z.midi_root,
                    "loVel": z.vel_lo,
                    "hiVel": z.vel_hi,
                    "sampleRate": z.sample_rate,
                    "channels": z.channels,
                    "bitsPerSample": z.bits_per_sample,
                    "totalFrames": z.total_frames,
                })
            })
            .collect();
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let handle = guard.registry.register(&staged_path)?;
        Ok(serde_json::json!({
            "mountId": mount_id,
            "fileName": safe_name,
            "mountKind": "zero_handle_pkzip",
            "zoneCount": zone_summaries.len(),
            "retainedOpenFds": retained_fds,
            "libraryUrl": handle,
            "zones": zone_summaries,
        }))
    } else {
        let cat = match vc_codec::dispatch_clean_room_sampler_import(
            &safe_name,
            &library_bytes,
            &vc_codec::DsEngineVocabulary::default_embedded(),
        ) {
            Ok(cat) => cat,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&mount_dir);
                return Err(TauriError::invalid(e.to_string()));
            }
        };
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let handle = guard.registry.register(&staged_path)?;
        let summary = format!(
            "Imported {} clean-room zone(s) ({} healed path fix(es)).",
            cat.zones.len(),
            cat.healed_path_fixes.len()
        );
        Ok(serde_json::json!({
            "mountId": mount_id,
            "fileName": safe_name,
            "mountKind": cat.source_format,
            "zoneCount": cat.zones.len(),
            "retainedOpenFds": 0,
            "libraryUrl": handle,
            "summary": summary,
        }))
    }
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) async fn rerecord_equal_depth_take(
    session_id: String,
    velocity_offset_blend: Option<f64>,
    target_peak_dbfs: Option<f64>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let blend = velocity_offset_blend.unwrap_or(0.0);
    if !blend.is_finite() || !(0.0..=1.0).contains(&blend) {
        return Err(TauriError::invalid(
            "velocityOffsetBlend must be finite within [0.0, 1.0].",
        ));
    }
    let peak_dbfs = target_peak_dbfs.unwrap_or(-2.20);
    if !peak_dbfs.is_finite() || !(-24.0..=-0.1).contains(&peak_dbfs) {
        return Err(TauriError::invalid(
            "targetPeakDbfs must be finite within [-24.0, -0.1].",
        ));
    }

    let (source_wav, label, work_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        (
            rec.source_wav.clone(),
            rec.label.clone(),
            rec.work_dir.clone(),
        )
    };

    let run_id = next_uid("eqdepth");
    let run_dir = work_dir.join("equal-depth-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();
    let source_wav_bg = source_wav.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Equal-Depth re-record cancelled."));
        }
        let raw_wav = read_source_wav_into_universal(&source_wav_bg)?;
        let policy = IngestPolicy {
            label: label.clone(),
            prefer_zero_copy_mount: false,
            ..IngestPolicy::default()
        };
        let route = route_incoming_audio_asset(&raw_wav, policy);
        let cfg = EqualDepthConfig {
            label,
            ..EqualDepthConfig::default()
        };
        let eq_res = rerecord_to_equal_depth_studio_canvas(&raw_wav, cfg);
        let soft_res = rerecord_soft_track_to_24bit_headroom(&raw_wav, peak_dbfs, None);
        let archival_splice = stream_full_mix_archival_spliced_master(&raw_wav, false);
        let blended = apply_dynamic_velocity_blend(
            &eq_res.out_channels,
            eq_res.receipt.original_capture_gain_offset_db,
            blend,
        );
        let mono_take2 = blended
            .first()
            .cloned()
            .ok_or_else(|| TauriError::internal("Equal-Depth output contained zero channels."))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Equal-Depth re-record cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let take2_path = run_dir_bg.join("take2-equal-depth.wav");
        let take2_sha =
            write_wav_f32_atomic_with_hash(&take2_path, eq_res.sample_rate, &mono_take2)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let gap_frames = (eq_res.sample_rate as usize) / 4;
        let two_take_bytes =
            build_locked_two_take_ab_wav_24bit(&raw_wav, &eq_res, None, gap_frames);
        let two_take_path = run_dir_bg.join("locked-two-take-ab-24bit.wav");
        report_export::atomic_write_bytes(&two_take_path, &two_take_bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        let two_take_sha = digest::sha256(&two_take_bytes);
        Ok((
            take2_path,
            two_take_path,
            take2_sha,
            two_take_sha,
            route.mode.badge_label().to_owned(),
            eq_res.receipt,
            soft_res.diagnostics,
            archival_splice,
        ))
    })
    .await;

    let (
        take2_path,
        two_take_path,
        take2_sha,
        two_take_sha,
        route_badge,
        eq_receipt,
        soft_diag,
        archival_splice,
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
    let take1_handle = guard.registry.register(&source_wav)?;
    let take2_handle = guard.registry.register(&take2_path)?;
    let two_take_handle = guard.registry.register(&two_take_path)?;
    let archival_summary = archival_splice.one_line_summary();
    let archival_bands_json: Vec<serde_json::Value> = archival_splice
        .bands
        .iter()
        .map(|b| {
            serde_json::json!({
                "label": b.label,
                "peakDbfs": b.peak_dbfs,
                "rmsDbfs": b.rms_dbfs,
                "crestDb": b.crest_db,
                "energySharePct": b.energy_share_pct,
                "subsonicExcursionRatio": b.subsonic_excursion_ratio,
            })
        })
        .collect();

    Ok(serde_json::json!({
        "runId": run_id,
        "ingestModeBadge": route_badge,
        "take1RawWavUrl": take1_handle,
        "take2EqualDepthWavUrl": take2_handle,
        "lockedTwoTakeAbWavUrl": two_take_handle,
        "take2Sha256": take2_sha,
        "lockedTwoTakeAbSha256": two_take_sha,
        "velocityOffsetBlend": blend,
        "equalDepthReceipt": {
            "containerBits": eq_receipt.container_bits,
            "detectedTrueBits": eq_receipt.detected_true_bits,
            "detectedQuantumLsb": eq_receipt.detected_quantum_lsb,
            "playableOnsetFrame": eq_receipt.playable_onset_frame,
            "onsetTrimMs": eq_receipt.onset_trim_ms,
            "rawLufsActive": eq_receipt.raw_lufs_active,
            "outLufsActive": eq_receipt.out_lufs_active,
            "peelStrengthPct": eq_receipt.peel_strength_pct,
            "floorAdvantageOverFaderDb": eq_receipt.floor_advantage_over_fader_db,
            "originalCaptureGainOffsetDb": eq_receipt.original_capture_gain_offset_db,
        },
        "softTrackDiagnostics": {
            "hissAdvantageOverFaderDb": soft_diag.hiss_advantage_over_fader_db,
            "rawEffectiveBits": soft_diag.raw_effective_bits,
            "effectiveOutputBits": 24.0_f64,
        },
        "transducerBandReceipt": {
            "summary": archival_summary,
            "sampleRate": archival_splice.sample_rate,
            "totalFrames": archival_splice.total_frames,
            "chunkFrames": archival_splice.chunk_frames,
            "chunksProcessed": archival_splice.chunks_processed,
            "nullResidualDbfs": archival_splice.null_residual_dbfs,
            "maxAbsReconstructionErr": archival_splice.max_abs_reconstruction_err,
            "dcOffsetLeft": archival_splice.dc_offset_left,
            "dcOffsetRight": archival_splice.dc_offset_right,
            "subsonicExcursionRatio": archival_splice.subsonic_excursion_ratio,
            "bands": archival_bands_json,
        },
    }))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn flatten_vector_layers(
    session_id: String,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    let (cues_path, work_dir) = {
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (_dry, cues) = rec.resolve_cues_run(None)?;
        (cues, rec.work_dir.clone())
    };
    let (source_layers, dur_ticks) = match guard.flatten_states.get(&session_id) {
        Some((layers, _)) if layers.len() >= 2 => {
            let inferred = infer_layers_duration_ticks(layers);
            (layers.clone(), inferred)
        }
        _ => build_default_tauri_canvas_layers(&cues_path),
    };
    let before_count = source_layers.len();
    let (compound, receipt) =
        vc_codec::flatten_layers_to_compound_vector(source_layers, 900, 1, dur_ticks, 18.0);
    let tube_count = compound.tonal_tubes.len();
    let compound_id = compound.layer_id;
    let preroll_ticks =
        u32::try_from((vc_codec::MASTER_TICKS_PER_SEC / 20).max(1)).unwrap_or(u32::MAX);
    let scene = vc_codec::VectorCodecSceneV1 {
        duration_ticks: dur_ticks.max(1),
        preroll_ticks,
        master_glue_gain_lin: vc_codec::SteffenSpline::constant(dur_ticks.max(1), 1.0),
        layers: vec![compound.clone()],
    };
    let vcs1_bytes = scene.to_vcs1_bytes();
    let scene_dir = work_dir.join("vector-scenes");
    ensure_private_dir(&scene_dir).map_err(|e| TauriError::internal(e.to_string()))?;
    let vcpack_path = scene_dir.join("flattened-compound.vcpack");
    report_export::atomic_write_bytes(&vcpack_path, &vcs1_bytes)
        .map_err(|e| TauriError::internal(e.to_string()))?;
    let vcpack_handle = guard.registry.register(&vcpack_path)?;
    guard
        .flatten_states
        .insert(session_id, (vec![compound], Some(receipt)));
    Ok(serde_json::json!({
        "beforeLayerCount": before_count,
        "afterLayerCount": 1,
        "compoundLayerId": compound_id,
        "tonalTubeCount": tube_count,
        "unflattenReady": true,
        "vcpackUrl": vcpack_handle,
        "vcpackByteLen": vcs1_bytes.len(),
    }))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
pub(crate) fn unflatten_vector_layers(
    session_id: String,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    if !guard.sessions.contains_key(&session_id) {
        return Err(TauriError::not_found("Session not found"));
    }
    let Some((layers_slot, receipt_slot)) = guard.flatten_states.get_mut(&session_id) else {
        return Err(TauriError::invalid(
            "No active compound vector flatten receipt exists for the requested session.",
        ));
    };
    let Some(receipt) = receipt_slot.take() else {
        return Err(TauriError::invalid(
            "Compound vector layers are already unflattened for the requested session.",
        ));
    };
    let restored = vc_codec::unflatten_compound_layer(receipt);
    let restored_count = restored.len();
    *layers_slot = restored;
    Ok(serde_json::json!({
        "restoredLayerCount": restored_count,
        "unflattenReady": false,
    }))
}

#[cfg(test)]
mod stage4_edge_case_tests {
    use super::*;

    #[test]
    fn stage4_sanitize_filename_blocks_whitespace_dot_traversal_escapes() {
        assert_eq!(sanitize_display_filename("  ..  "), "uploaded-audio.wav");
        assert_eq!(sanitize_display_filename(" . "), "uploaded-audio.wav");
        assert_eq!(sanitize_display_filename("..:"), "uploaded-audio.wav");
        assert_eq!(sanitize_display_filename("..."), "uploaded-audio.wav");
        assert_eq!(sanitize_display_filename("take_01.wav."), "take_01.wav");
        assert_eq!(
            sanitize_display_filename("/tmp/nested/solo.wav"),
            "solo.wav"
        );
    }

    #[test]
    fn stage4_parse_studio_rig_rejects_f32_overflow_negative_indices_and_bad_patterns() {
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = studio_catalog::mic_catalog();
        let surfaces = studio_catalog::surface_catalog();

        assert!(
            parse_studio_rig_config(&serde_json::json!(null), &sources, &mics, &surfaces).is_err()
        );
        assert!(parse_studio_rig_config(
            &serde_json::json!({ "dimensions_m": [1e308, 4.0, 3.0] }),
            &sources,
            &mics,
            &surfaces
        )
        .is_err());
        assert!(parse_studio_rig_config(
            &serde_json::json!({ "temperature_c": 1e308 }),
            &sources,
            &mics,
            &surfaces
        )
        .is_err());
        assert!(parse_studio_rig_config(
            &serde_json::json!({ "source_index": -1 }),
            &sources,
            &mics,
            &surfaces
        )
        .is_err());
        assert!(parse_studio_rig_config(
            &serde_json::json!({
                "mics": [{ "label": "M1", "pattern_override": "not_a_real_pattern" }]
            }),
            &sources,
            &mics,
            &surfaces
        )
        .is_err());
        assert!(parse_studio_rig_config(
            &serde_json::json!({
                "mics": [{ "label": "M1", "aim": { "tilt_x_deg": 1e308 } }]
            }),
            &sources,
            &mics,
            &surfaces
        )
        .is_err());
    }

    #[test]
    fn stage4_layer_window_and_gap_bounds_resist_zero_rate_empty_nan_and_384k() {
        assert!(resolve_layer_analysis_window(0, 0, 0.0, 1.0).is_err());
        assert!(resolve_layer_analysis_window(48_000, 0, 0.0, 1.0).is_err());
        assert!(resolve_layer_analysis_window(48_000, 7_999, 0.0, 1.0).is_err());
        assert!(resolve_layer_analysis_window(48_000, 384_001, 0.0, 1.0).is_err());
        assert!(resolve_layer_analysis_window(48_000, 48_000, f64::NAN, 1.0).is_err());
        assert!(resolve_layer_analysis_window(48_000, 48_000, 2.0, 0.5).is_err());

        let (s0_8k, s1_8k) = resolve_layer_analysis_window(8_000, 8_000, 0.0, 1.0).unwrap();
        assert_eq!((s0_8k, s1_8k), (0, 8_000));
        let (s0_384k, s1_384k) =
            resolve_layer_analysis_window(384_000, 384_000, 0.25, 0.75).unwrap();
        assert_eq!((s0_384k, s1_384k), (96_000, 288_000));

        assert!(resolve_gap_repair_bounds(0, 48_000, 0.0, 1.0).is_err());
        assert!(resolve_gap_repair_bounds(48_000, 0, 0.0, 1.0).is_err());
        assert!(resolve_gap_repair_bounds(48_000, 48_000, f64::INFINITY, 1.0).is_err());
        assert!(resolve_gap_repair_bounds(48_000, 48_000, 1e308, 1.0).is_err());
        let (g0, g1, gs, gms) = resolve_gap_repair_bounds(384_000, 384_000, 0.1, 10.0).unwrap();
        assert_eq!(g0, 38_400);
        assert_eq!(g1, 38_400 + 1_536);
        assert!((gs - 0.1).abs() < 1e-9);
        assert!((gms - 4.0).abs() < 1e-9);
    }

    #[test]
    fn stage4_canvas_layers_clamp_nyquist_at_8khz_and_preserve_long_flatten_duration() {
        use vectracraft_mono::region_edit::DryRegionContext;

        let root = std::env::temp_dir().join(format!("sc_tauri_s4_{}", next_uid("t")));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let cues_path = root.join("cues_8k_extreme.json");
        let mono_8k = vec![0.1_f32; 16_000];
        let mut perf = reperform::analyze_guitar(&mono_8k, 8_000).unwrap();
        if let Some(note) = perf.notes_mut().first_mut() {
            if let Some(hz) = note.hz.first_mut() {
                *hz = 1e200;
            }
        }
        std::fs::write(&cues_path, serde_json::to_vec(&perf).unwrap()).unwrap();

        let (layers, dur_ticks) = build_default_tauri_canvas_layers(&cues_path);
        assert_eq!(layers.len(), 2);
        assert_eq!(dur_ticks, 2 * vc_codec::MASTER_TICKS_PER_SEC);
        assert_eq!(infer_layers_duration_ticks(&layers), dur_ticks);
        for layer in &layers {
            for tube in &layer.tonal_tubes {
                for knot in &tube.spine_cents.knots {
                    assert!(knot.val.is_finite(), "spline cents must stay finite");
                }
            }
            for res in &layer.resonators {
                assert!(res.center_hz.is_finite() && res.center_hz < 4_000.0);
            }
            for tr in &layer.transients {
                assert!(tr.center_hz.is_finite() && tr.center_hz < 4_000.0);
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn stage4_rehydrate_session_rejects_dot_colon_and_whitespace_keys() {
        let mut app = TauriAppState::new();
        let root = app.registry.workspace_root().to_path_buf();
        assert!(!app.ensure_session_rehydrated("."));
        assert!(!app.ensure_session_rehydrated(".."));
        assert!(!app.ensure_session_rehydrated("  upload-1  "));
        assert!(!app.ensure_session_rehydrated("C:evil"));
        assert!(!app.ensure_session_rehydrated("bad\0id"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
