// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tauri 2 IPC commands for clean-room external sampler library mounting with bounded LRU
//! eviction, Equal-Depth studio canvas re-recording, and lossless compound vector layer
//! flatten/unflatten (peeled from `tauri_vector_and_session_commands.rs`).

use super::*;
use std::time::SystemTime;
use vectracraft_mono::{
    equal_depth_canvas::{
        apply_dynamic_velocity_blend, build_locked_two_take_ab_wav_24bit,
        rerecord_to_equal_depth_studio_canvas, stream_full_mix_archival_spliced_master,
        EqualDepthConfig,
    },
    ingest_router::{route_incoming_audio_asset, IngestPolicy},
    pipeline::write_wav_f32_atomic_with_hash,
    report_export,
    soft_track_rerecorder::rerecord_soft_track_to_24bit_headroom,
};

fn dir_regular_bytes(root: &Path) -> u64 {
    let mut total = 0_u64;
    let Ok(entries) = std::fs::read_dir(root) else {
        return 0;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.file_type().is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.file_type().is_dir() {
            total = total.saturating_add(dir_regular_bytes(&path));
        }
    }
    total
}

pub(crate) fn evict_mounted_libs_lru(
    mounted_libs_root: &Path,
    protected_mount_id: &str,
    max_dirs: usize,
    max_total_bytes: u64,
) {
    let Ok(entries) = std::fs::read_dir(mounted_libs_root) else {
        return;
    };
    let mut dirs: Vec<(SystemTime, String, PathBuf, u64)> = Vec::new();
    let mut total_bytes = 0_u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let bytes = dir_regular_bytes(&path);
        total_bytes = total_bytes.saturating_add(bytes);
        dirs.push((mtime, name, path, bytes));
    }
    // Sort oldest first; break equal-mtime ties by mount directory name so eviction order stays deterministic.
    dirs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut remaining_dirs = dirs.len();
    for (_, name, path, bytes) in dirs {
        if remaining_dirs <= max_dirs && total_bytes <= max_total_bytes {
            break;
        }
        if name == protected_mount_id {
            continue;
        }
        if std::fs::remove_dir_all(&path).is_ok() {
            remaining_dirs = remaining_dirs.saturating_sub(1);
            total_bytes = total_bytes.saturating_sub(bytes);
        }
    }
}

enum MountedLibraryOutcome {
    Zip {
        staged_path: PathBuf,
        retained_fds: usize,
        zone_summaries: Vec<serde_json::Value>,
    },
    CleanRoom {
        staged_path: PathBuf,
        source_format: String,
        zone_count: usize,
        summary: String,
    },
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
    let mounted_libs_root = workspace_root.join("mounted-libs");
    let mount_dir = mounted_libs_root.join(&mount_id);
    let mount_dir_bg = mount_dir.clone();
    let mounted_libs_root_bg = mounted_libs_root.clone();
    let mount_id_bg = mount_id.clone();
    let safe_name_bg = safe_name.clone();

    let bg_res = run_blocking_cancellable(&state, None, move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("External library mount cancelled."));
        }
        ensure_private_dir(&mount_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let staged_path = mount_dir_bg.join(&safe_name_bg);
        write_private_file(&staged_path, &library_bytes, true)
            .map_err(|e| TauriError::internal(e.to_string()))?;

        let is_zip = lower.ends_with(".dslibrary")
            || lower.ends_with(".sclib")
            || (library_bytes.len() >= 4 && &library_bytes[0..4] == b"PK\x03\x04");
        let outcome = if is_zip {
            let fd_before = vc_codec::count_open_file_descriptors();
            let zones = match vc_codec::mount_pkzip_dslibrary_zero_handle(&staged_path) {
                Ok(z) => z,
                Err(vc_codec::DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                    return Err(TauriError::invalid(format!(
                        "Refused DRM-encrypted archive: {msg}"
                    )));
                }
                Err(other) => {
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
            MountedLibraryOutcome::Zip {
                staged_path,
                retained_fds,
                zone_summaries,
            }
        } else {
            let cat = vc_codec::dispatch_clean_room_sampler_import(
                &safe_name_bg,
                &library_bytes,
                &vc_codec::DsEngineVocabulary::default_embedded(),
            )
            .map_err(|e| TauriError::invalid(e.to_string()))?;
            let summary = format!(
                "Imported {} clean-room zone(s) ({} healed path fix(es)).",
                cat.zones.len(),
                cat.healed_path_fixes.len()
            );
            MountedLibraryOutcome::CleanRoom {
                staged_path,
                source_format: cat.source_format.to_string(),
                zone_count: cat.zones.len(),
                summary,
            }
        };
        evict_mounted_libs_lru(
            &mounted_libs_root_bg,
            &mount_id_bg,
            MAX_MOUNTED_LIBS,
            MAX_MOUNTED_LIBS_BYTES,
        );
        Ok(outcome)
    })
    .await;

    let outcome = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&mount_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    match outcome {
        MountedLibraryOutcome::Zip {
            staged_path,
            retained_fds,
            zone_summaries,
        } => {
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
        }
        MountedLibraryOutcome::CleanRoom {
            staged_path,
            source_format,
            zone_count,
            summary,
        } => {
            let handle = guard.registry.register(&staged_path)?;
            Ok(serde_json::json!({
                "mountId": mount_id,
                "fileName": safe_name,
                "mountKind": source_format,
                "zoneCount": zone_count,
                "retainedOpenFds": 0,
                "libraryUrl": handle,
                "summary": summary,
            }))
        }
    }
}

fn prepare_blended_equal_depth_and_two_take(
    raw_wav: &vectracraft_mono::equal_depth_canvas::UniversalWav,
    cfg: EqualDepthConfig,
    blend: f64,
) -> Result<
    (
        Vec<f32>,
        Vec<u8>,
        u32,
        vectracraft_mono::equal_depth_canvas::EqualDepthZoneReceipt,
    ),
    TauriError,
> {
    let mut eq_res = rerecord_to_equal_depth_studio_canvas(raw_wav, cfg);
    let blended = apply_dynamic_velocity_blend(
        &eq_res.out_channels,
        eq_res.receipt.original_capture_gain_offset_db,
        blend,
    );
    let mono_take2 = blended
        .first()
        .cloned()
        .ok_or_else(|| TauriError::internal("Equal-Depth output contained zero channels."))?;
    eq_res.out_channels = blended
        .iter()
        .map(|ch| ch.iter().map(|&v| f64::from(v)).collect())
        .collect();
    let gap_frames = (eq_res.sample_rate as usize) / 4;
    let two_take_bytes = build_locked_two_take_ab_wav_24bit(raw_wav, &eq_res, None, gap_frames);
    Ok((
        mono_take2,
        two_take_bytes,
        eq_res.sample_rate,
        eq_res.receipt,
    ))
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
        let (mono_take2, two_take_bytes, eq_sample_rate, eq_receipt) =
            prepare_blended_equal_depth_and_two_take(&raw_wav, cfg, blend)?;
        let soft_res = rerecord_soft_track_to_24bit_headroom(&raw_wav, peak_dbfs, None);
        let archival_splice = stream_full_mix_archival_spliced_master(&raw_wav, false);
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Equal-Depth re-record cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let take2_path = run_dir_bg.join("take2-equal-depth.wav");
        let take2_sha = write_wav_f32_atomic_with_hash(&take2_path, eq_sample_rate, &mono_take2)
            .map_err(|e| TauriError::internal(e.to_string()))?
            .sha256;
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
            eq_receipt,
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
    let _ = guard.ensure_session_rehydrated(&session_id);
    if !guard.sessions.contains_key(&session_id) {
        let _ = std::fs::remove_dir_all(&run_dir);
        return Err(TauriError::not_found("Session not found"));
    }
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

    #[test]
    fn stage4_wav_sanitization_and_bounded_file_guards() {
        let root = std::env::temp_dir().join(format!("sc_tauri_s4_wav_{}", next_uid("w")));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let bad_samples: Vec<f32> = vec![
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e-20,
            -1.0e-20,
            1.0e30,
            -1.0e30,
            0.25,
        ];
        let write_raw_ieee_wav = |dst: &Path, sr: u32, samples: &[f32]| {
            let data_bytes = (samples.len() * 4) as u32;
            let mut raw = Vec::with_capacity(44 + data_bytes as usize);
            raw.extend_from_slice(b"RIFF");
            raw.extend_from_slice(&(36_u32 + data_bytes).to_le_bytes());
            raw.extend_from_slice(b"WAVEfmt ");
            raw.extend_from_slice(&16_u32.to_le_bytes());
            raw.extend_from_slice(&3_u16.to_le_bytes());
            raw.extend_from_slice(&1_u16.to_le_bytes());
            raw.extend_from_slice(&sr.to_le_bytes());
            raw.extend_from_slice(&(sr.saturating_mul(4)).to_le_bytes());
            raw.extend_from_slice(&4_u16.to_le_bytes());
            raw.extend_from_slice(&32_u16.to_le_bytes());
            raw.extend_from_slice(b"data");
            raw.extend_from_slice(&data_bytes.to_le_bytes());
            for s in samples {
                raw.extend_from_slice(&s.to_le_bytes());
            }
            std::fs::write(dst, &raw).unwrap();
        };
        let wav_path = root.join("edge_384k.wav");
        write_raw_ieee_wav(&wav_path, 384_000, &bad_samples);
        let loaded = read_source_wav_into_universal(&wav_path).unwrap();
        assert_eq!(loaded.sample_rate, 384_000);
        assert_eq!(loaded.channels, 2);
        assert_eq!(loaded.ch_data[0].len(), bad_samples.len());
        assert_eq!(loaded.ch_data[0][0], 0.0);
        assert_eq!(loaded.ch_data[0][1], 0.0);
        assert_eq!(loaded.ch_data[0][2], 0.0);
        assert_eq!(loaded.ch_data[0][3], 0.0);
        assert_eq!(loaded.ch_data[0][4], 0.0);
        assert_eq!(loaded.ch_data[0][5], 1.0e4);
        assert_eq!(loaded.ch_data[0][6], -1.0e4);
        assert!((loaded.ch_data[0][7] - 0.25).abs() < 1.0e-6);

        let low_rate = root.join("bad_4k.wav");
        write_raw_ieee_wav(&low_rate, 4_000, &[0.1, 0.2]);
        assert!(read_source_wav_into_universal(&low_rate).is_err());

        let high_rate = root.join("bad_500k.wav");
        write_raw_ieee_wav(&high_rate, 500_000, &[0.1, 0.2]);
        assert!(read_source_wav_into_universal(&high_rate).is_err());

        let empty_wav = root.join("empty.wav");
        write_raw_ieee_wav(&empty_wav, 48_000, &[]);
        assert!(read_source_wav_into_universal(&empty_wav).is_err());

        assert!(sha256_file(&root).is_err());
        let cues_stub = root.join("cues.json");
        std::fs::write(&cues_stub, b"{}").unwrap();
        let oversized = vec![b' '; (MAX_REPORT_MD_BYTES as usize) + 64];
        std::fs::write(root.join("render_instructions.json"), oversized).unwrap();
        assert!(load_sibling_render_instructions(&cues_stub).is_none());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn equal_depth_two_take_ab_wav_honors_nonzero_velocity_offset_blend() {
        let sr = 48_000_u32;
        let frames = 12_000_usize;
        let quiet_ch: Vec<f64> = (0..frames)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                0.04 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
            })
            .collect();
        let raw_wav = vectracraft_mono::equal_depth_canvas::UniversalWav {
            channels: 1,
            sample_rate: sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![quiet_ch],
        };

        let (_mono_unblended, ab_unblended, _, receipt_0) =
            prepare_blended_equal_depth_and_two_take(&raw_wav, EqualDepthConfig::default(), 0.0)
                .unwrap();
        let (mono_blended, ab_blended, out_sr, receipt_1) =
            prepare_blended_equal_depth_and_two_take(&raw_wav, EqualDepthConfig::default(), 1.0)
                .unwrap();
        assert_eq!(out_sr, sr);
        assert!(receipt_0.original_capture_gain_offset_db.abs() > 0.5);
        assert_eq!(
            receipt_0.original_capture_gain_offset_db,
            receipt_1.original_capture_gain_offset_db
        );
        assert_ne!(ab_unblended, ab_blended);

        let decoded_ab =
            vectracraft_mono::equal_depth_canvas::decode_universal_wav_bytes(&ab_blended, None)
                .unwrap();
        let n0 = receipt_1.playable_onset_frame;
        let take_frames = frames.saturating_sub(n0);
        let gap_frames = (sr as usize) / 4;
        let t2_start = take_frames + gap_frames;
        let interior_len = take_frames.saturating_sub(2_000);
        assert!(interior_len > 2_000);
        let take2_interior = &decoded_ab.ch_data[0][t2_start..t2_start + interior_len];
        let mono_interior = &mono_blended[n0..n0 + interior_len];
        let max_diff = take2_interior
            .iter()
            .zip(mono_interior.iter())
            .map(|(&a, &b)| (a - f64::from(b)).abs())
            .fold(0.0_f64, f64::max);
        assert!(
            max_diff < 1.0e-4,
            "Take-2 segment inside locked A/B WAV diverged from velocity-blended Take-2: {max_diff}"
        );
    }

    #[cfg(not(feature = "tauri-native"))]
    fn block_on_headless_test<F: std::future::Future>(fut: F) -> F::Output {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let mut pinned = std::pin::pin!(fut);
        loop {
            if let std::task::Poll::Ready(val) = pinned.as_mut().poll(&mut cx) {
                return val;
            }
            std::thread::yield_now();
        }
    }

    #[cfg(not(feature = "tauri-native"))]
    #[test]
    fn stage4_rerecord_equal_depth_applies_velocity_blend_to_locked_two_take_ab_and_lru_rehydrates()
    {
        let managed = ManagedAppState(Mutex::new(TauriAppState::new()));
        let workspace_root = {
            let guard = managed.0.lock().unwrap();
            guard.registry.workspace_root().to_path_buf()
        };

        let sr = 48_000_u32;
        let frames = 24_000_usize;
        let quiet_take: Vec<f32> = (0..frames)
            .map(|i| {
                let t = (i as f32) / (sr as f32);
                0.035 * (std::f32::consts::TAU * 220.0 * t).sin()
            })
            .collect();
        let seed_wav_path = workspace_root.join("seed_quiet.wav");
        std::fs::create_dir_all(&workspace_root).unwrap();
        write_wav_f32_atomic_with_hash(&seed_wav_path, sr, &quiet_take).unwrap();
        let seed_bytes = std::fs::read(&seed_wav_path).unwrap();

        let ref_loaded =
            block_on_headless_test(load_reference_session(None, State { inner: &managed }))
                .expect("load slow-solo-ref");
        let target_sid = ref_loaded["id"].as_str().unwrap().to_string();
        assert_eq!(target_sid, "slow-solo-ref");
        let mut quiet_sid = String::new();
        for k in 0..8 {
            let filler = block_on_headless_test(import_wav(
                format!("filler_{k}.wav"),
                seed_bytes.clone(),
                None,
                State { inner: &managed },
            ))
            .expect("import filler");
            quiet_sid = filler["id"].as_str().unwrap().to_string();
        }
        {
            let guard = managed.0.lock().unwrap();
            assert!(
                !guard.sessions.contains_key(&target_sid),
                "persisted reference session must be evicted from 8-slot LRU before rehydration check"
            );
        }

        let rig_json = serde_json::json!({
            "mics": [{ "label": "M1", "catalog_index": 0, "enabled": true }]
        });
        let pipe_out = block_on_headless_test(pipeline_render(
            target_sid.clone(),
            false,
            false,
            rig_json,
            None,
            None,
            Some(0.0),
            None,
            State { inner: &managed },
        ))
        .expect("pipeline_render must rehydrate evicted session");
        assert!(pipe_out["runId"].as_str().is_some());

        let meas_out = block_on_headless_test(get_take_measurement(
            target_sid.clone(),
            "original".to_string(),
            None,
            None,
            None,
            State { inner: &managed },
        ))
        .expect("get_take_measurement must rehydrate evicted session");
        assert!(meas_out.is_object());

        let eq_unblended = block_on_headless_test(rerecord_equal_depth_take(
            quiet_sid.clone(),
            Some(0.0),
            Some(-2.20),
            None,
            State { inner: &managed },
        ))
        .expect("rerecord blend 0.0");
        let eq_blended = block_on_headless_test(rerecord_equal_depth_take(
            quiet_sid,
            Some(1.0),
            Some(-2.20),
            None,
            State { inner: &managed },
        ))
        .expect("rerecord blend 1.0");
        assert_ne!(
            eq_unblended["take2Sha256"], eq_blended["take2Sha256"],
            "quiet take must shift under velocityOffsetBlend = 1.0"
        );
        assert_ne!(
            eq_unblended["lockedTwoTakeAbSha256"], eq_blended["lockedTwoTakeAbSha256"],
            "locked-two-take-ab-24bit.wav must reflect velocityOffsetBlend = 1.0"
        );

        let _ = std::fs::remove_dir_all(&workspace_root);
    }
}
