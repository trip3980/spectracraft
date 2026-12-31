// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stateless `StudioRig` IPC configuration parsers, filename sanitizers, and revision session
//! payload builders for the `src-tauri` mobile shell.

use super::*;

pub(crate) fn sanitize_display_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("uploaded-audio.wav");
    let clean: String = base
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .take(120)
        .collect();
    let trimmed = clean.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '.') {
        "uploaded-audio.wav".to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_pattern(s: &str) -> Option<studio_catalog::Pattern> {
    match s.to_ascii_lowercase().as_str() {
        "omni" => Some(studio_catalog::Pattern::Omni),
        "wide_cardioid" | "wide" => Some(studio_catalog::Pattern::WideCardioid),
        "cardioid" => Some(studio_catalog::Pattern::Cardioid),
        "supercardioid" | "super" => Some(studio_catalog::Pattern::Supercardioid),
        "hypercardioid" | "hyper" => Some(studio_catalog::Pattern::Hypercardioid),
        "figure8" | "figure_8" | "figure-8" => Some(studio_catalog::Pattern::Figure8),
        _ => None,
    }
}

pub(crate) fn pattern_key(p: studio_catalog::Pattern) -> &'static str {
    match p {
        studio_catalog::Pattern::Omni => "omni",
        studio_catalog::Pattern::WideCardioid => "wide_cardioid",
        studio_catalog::Pattern::Cardioid => "cardioid",
        studio_catalog::Pattern::Supercardioid => "supercardioid",
        studio_catalog::Pattern::Hypercardioid => "hypercardioid",
        studio_catalog::Pattern::Figure8 => "figure8",
    }
}

pub(crate) fn room_preset_key(p: studio_catalog::RoomPreset) -> &'static str {
    match p {
        studio_catalog::RoomPreset::Small => "small",
        studio_catalog::RoomPreset::Medium => "medium",
        studio_catalog::RoomPreset::Large => "large",
        studio_catalog::RoomPreset::Open => "open",
        studio_catalog::RoomPreset::Direct => "direct",
    }
}

fn parse_room_preset(s: &str) -> Option<studio_catalog::RoomPreset> {
    match s.trim().to_ascii_lowercase().as_str() {
        "small" => Some(studio_catalog::RoomPreset::Small),
        "medium" => Some(studio_catalog::RoomPreset::Medium),
        "large" => Some(studio_catalog::RoomPreset::Large),
        "open" | "open_field" => Some(studio_catalog::RoomPreset::Open),
        "direct" => Some(studio_catalog::RoomPreset::Direct),
        _ => None,
    }
}

pub(crate) fn source_symbol_key(sym: studio_catalog::SourceSymbol) -> &'static str {
    match sym {
        studio_catalog::SourceSymbol::Unknown => "unknown",
        studio_catalog::SourceSymbol::Guitar => "guitar",
        studio_catalog::SourceSymbol::Amp => "amp",
        studio_catalog::SourceSymbol::Bowed => "bowed",
        studio_catalog::SourceSymbol::Wind => "wind",
        studio_catalog::SourceSymbol::Brass => "brass",
        studio_catalog::SourceSymbol::Percussion => "percussion",
        studio_catalog::SourceSymbol::Keyboard => "keyboard",
        studio_catalog::SourceSymbol::Voice => "voice",
        studio_catalog::SourceSymbol::Ensemble => "ensemble",
    }
}

fn parse_finite_f32(val: &serde_json::Value, field: &str) -> Result<f32, TauriError> {
    let raw = val
        .as_f64()
        .ok_or_else(|| TauriError::invalid(format!("{field} must be a finite number")))?;
    let cast = raw as f32;
    if !raw.is_finite() || !cast.is_finite() {
        return Err(TauriError::invalid(format!(
            "{field} must be a finite f32 number"
        )));
    }
    Ok(cast)
}

fn parse_usize_u64(val: &serde_json::Value, field: &str) -> Result<usize, TauriError> {
    let raw = val
        .as_u64()
        .ok_or_else(|| TauriError::invalid(format!("{field} must be a non-negative integer")))?;
    usize::try_from(raw)
        .map_err(|_| TauriError::invalid(format!("{field} exceeds platform index range")))
}

fn parse_vec3_f32(val: &serde_json::Value, field: &str) -> Result<[f32; 3], TauriError> {
    let arr = val
        .as_array()
        .ok_or_else(|| TauriError::invalid(format!("{field} must be an array of 3 numbers")))?;
    if arr.len() != 3 {
        return Err(TauriError::invalid(format!(
            "{field} must contain exactly 3 finite numbers"
        )));
    }
    Ok([
        parse_finite_f32(&arr[0], &format!("{field}[0]"))?,
        parse_finite_f32(&arr[1], &format!("{field}[1]"))?,
        parse_finite_f32(&arr[2], &format!("{field}[2]"))?,
    ])
}

pub fn parse_studio_rig_config(
    cfg: &serde_json::Value,
    sources: &[studio_catalog::SourceEntry],
    mics: &[studio_catalog::MicEntry],
    surfaces: &[studio_catalog::SurfaceEntry],
) -> Result<studio_catalog::StudioRig, TauriError> {
    if !cfg.is_object() {
        return Err(TauriError::invalid(
            "StudioRig config must be a JSON object",
        ));
    }
    let mut rig = studio_catalog::StudioRig::default();
    if let Some(p_val) = cfg.get("room_preset").filter(|v| !v.is_null()) {
        let p = p_val
            .as_str()
            .ok_or_else(|| TauriError::invalid("room_preset must be a string"))?;
        let preset = parse_room_preset(p).ok_or_else(|| {
            TauriError::invalid(format!(
                "room_preset '{}' is not a supported room preset",
                sanitize_ipc_title(p)
            ))
        })?;
        rig.apply_preset(preset);
    }
    if let Some(dims_val) = cfg.get("dimensions_m").filter(|v| !v.is_null()) {
        rig.dimensions_m = parse_vec3_f32(dims_val, "dimensions_m")?;
    }
    if let Some(idx_val) = cfg.get("source_index").filter(|v| !v.is_null()) {
        rig.source_index = parse_usize_u64(idx_val, "source_index")?;
    }
    if let Some(off_val) = cfg.get("source_offset_m").filter(|v| !v.is_null()) {
        rig.source_offset_m = parse_vec3_f32(off_val, "source_offset_m")?;
    }
    if let Some(v) = cfg.get("source_lock_center_xy").filter(|v| !v.is_null()) {
        rig.source_lock_center_xy = v
            .as_bool()
            .ok_or_else(|| TauriError::invalid("source_lock_center_xy must be a boolean"))?;
    }
    if let Some(v) = cfg.get("source_lock_height_5ft").filter(|v| !v.is_null()) {
        rig.source_lock_height_5ft = v
            .as_bool()
            .ok_or_else(|| TauriError::invalid("source_lock_height_5ft must be a boolean"))?;
    }
    if let Some(faces_val) = cfg.get("surface_faces").filter(|v| !v.is_null()) {
        let faces = faces_val.as_array().ok_or_else(|| {
            TauriError::invalid("surface_faces must be an array of 6 surface indices")
        })?;
        if faces.len() != 6 {
            return Err(TauriError::invalid(
                "surface_faces must contain exactly 6 surface indices",
            ));
        }
        for (i, f) in faces.iter().enumerate() {
            rig.surface_faces[i] = parse_usize_u64(f, &format!("surface_faces[{i}]"))?;
        }
    }
    if let Some(t_val) = cfg.get("temperature_c").filter(|v| !v.is_null()) {
        rig.temperature_c = parse_finite_f32(t_val, "temperature_c")?;
    }
    if let Some(mics_val) = cfg.get("mics").filter(|v| !v.is_null()) {
        let mic_arr = mics_val
            .as_array()
            .ok_or_else(|| TauriError::invalid("StudioRig.mics must be an array"))?;
        if mic_arr.is_empty() {
            return Err(TauriError::invalid(
                "StudioRig.mics cannot be empty (at least 1 mic slot is required)",
            ));
        }
        if mic_arr.len() > studio_catalog::StudioRig::MAX_MIC_SLOTS {
            return Err(TauriError::invalid(format!(
                "StudioRig.mics exceeds maximum {} slots",
                studio_catalog::StudioRig::MAX_MIC_SLOTS
            )));
        }
        let mut parsed = Vec::with_capacity(mic_arr.len());
        for (mi, mv) in mic_arr.iter().enumerate() {
            if !mv.is_object() {
                return Err(TauriError::invalid(format!(
                    "StudioRig.mics[{mi}] must be a JSON object"
                )));
            }
            let mut slot = studio_catalog::MicSlot::sm7_baseline();
            slot.label = match mv.get("label").filter(|v| !v.is_null()) {
                Some(label_val) => {
                    let raw_label = label_val.as_str().ok_or_else(|| {
                        TauriError::invalid(format!("mics[{mi}].label must be a string"))
                    })?;
                    if raw_label.len() > MAX_IPC_TITLE_LEN * 4 {
                        return Err(TauriError::invalid(format!(
                            "mics[{mi}].label exceeds maximum allowed byte length"
                        )));
                    }
                    let cleaned = sanitize_ipc_title(raw_label);
                    if cleaned == "VectraCraft Session" && raw_label.trim() != "VectraCraft Session"
                    {
                        format!("Mic {}", mi + 1)
                    } else {
                        cleaned
                    }
                }
                None => format!("Mic {}", mi + 1),
            };
            if let Some(ci_val) = mv.get("catalog_index").filter(|v| !v.is_null()) {
                slot.catalog_index = parse_usize_u64(ci_val, &format!("mics[{mi}].catalog_index"))?;
            }
            if let Some(ps_val) = mv.get("pattern_override").filter(|v| !v.is_null()) {
                let ps = ps_val.as_str().ok_or_else(|| {
                    TauriError::invalid(format!("mics[{mi}].pattern_override must be a string"))
                })?;
                if ps.trim().is_empty() {
                    slot.pattern_override = None;
                } else {
                    let pat = parse_pattern(ps.trim()).ok_or_else(|| {
                        TauriError::invalid(format!(
                            "mics[{mi}].pattern_override '{ps}' is not a supported polar pattern"
                        ))
                    })?;
                    slot.pattern_override = Some(pat);
                }
            }
            if let Some(off_val) = mv.get("offset_m").filter(|v| !v.is_null()) {
                slot.offset_m = parse_vec3_f32(off_val, &format!("mics[{mi}].offset_m"))?;
            }
            if let Some(aim) = mv.get("aim").filter(|v| !v.is_null()) {
                if !aim.is_object() {
                    return Err(TauriError::invalid(format!(
                        "mics[{mi}].aim must be a JSON object"
                    )));
                }
                if let Some(v) = aim.get("tilt_x_deg").filter(|v| !v.is_null()) {
                    slot.aim.tilt_x_deg =
                        parse_finite_f32(v, &format!("mics[{mi}].aim.tilt_x_deg"))?;
                }
                if let Some(v) = aim.get("roll_y_deg").filter(|v| !v.is_null()) {
                    slot.aim.roll_y_deg =
                        parse_finite_f32(v, &format!("mics[{mi}].aim.roll_y_deg"))?;
                }
                if let Some(v) = aim.get("heading_z_deg").filter(|v| !v.is_null()) {
                    slot.aim.heading_z_deg =
                        parse_finite_f32(v, &format!("mics[{mi}].aim.heading_z_deg"))?;
                }
                if let Some(v) = aim.get("follow_source").filter(|v| !v.is_null()) {
                    slot.aim.follow_source = v.as_bool().ok_or_else(|| {
                        TauriError::invalid(format!("mics[{mi}].aim.follow_source must be boolean"))
                    })?;
                }
            }
            if let Some(en_val) = mv.get("enabled").filter(|v| !v.is_null()) {
                slot.enabled = en_val.as_bool().ok_or_else(|| {
                    TauriError::invalid(format!("mics[{mi}].enabled must be bool"))
                })?;
            }
            parsed.push(slot);
        }
        rig.mics = parsed;
    }
    if let Some(sel_val) = cfg.get("selected_mic").filter(|v| !v.is_null()) {
        rig.selected_mic = parse_usize_u64(sel_val, "selected_mic")?;
    }
    rig.validate(sources.len(), mics.len(), surfaces.len())
        .map_err(|e| TauriError::invalid(e.to_string()))?;
    rig.clamp_all();
    Ok(rig)
}

pub(crate) fn load_sibling_render_instructions(
    cues_path: &Path,
) -> Option<reperform::DryRenderInstructions> {
    let instr_path = cues_path.parent()?.join("render_instructions.json");
    if !instr_path.is_file() {
        return None;
    }
    let file = std::fs::File::open(instr_path).ok()?;
    serde_json::from_reader(file).ok()
}

/// Delegate note summarization and transition evidence extraction strictly to
/// `vectracraft_mono::reperform::Performance` (zero duplicate math in `src-tauri`).
fn summarize_cues_via_core(
    cues: serde_json::Value,
    cues_json_path: Option<&Path>,
) -> (serde_json::Value, serde_json::Value) {
    match serde_json::from_value::<Performance>(cues) {
        Ok(perf) => {
            let instr = cues_json_path
                .and_then(load_sibling_render_instructions)
                .filter(|i| !i.is_empty());
            (
                serde_json::to_value(perf.summarize_notes_with_instructions(instr.as_ref()))
                    .unwrap_or_else(|_| serde_json::json!([])),
                serde_json::to_value(perf.transition_evidence())
                    .unwrap_or_else(|_| serde_json::json!([])),
            )
        }
        Err(_) => (serde_json::json!([]), serde_json::json!([])),
    }
}

pub(crate) struct RevisionPayloadSpec<'a> {
    pub(crate) verification: serde_json::Value,
    pub(crate) cues: serde_json::Value,
    pub(crate) dry_wav_path: &'a Path,
    pub(crate) cues_json_path: &'a Path,
    pub(crate) active_dry_run_id: Option<String>,
    pub(crate) stage1_base: Option<serde_json::Value>,
}

pub(crate) fn build_session_payload_for_revision(
    rec: &TauriSessionRecord,
    spec: RevisionPayloadSpec<'_>,
    registry: &mut ScopedHandleRegistry,
) -> Result<serde_json::Value, TauriError> {
    let RevisionPayloadSpec {
        mut verification,
        cues,
        dry_wav_path,
        cues_json_path,
        active_dry_run_id,
        stage1_base,
    } = spec;
    let source_handle = registry.register(&rec.source_wav)?;
    let dry_handle = registry.register(dry_wav_path)?;
    let cues_handle = registry.register(cues_json_path)?;

    if let Some(v_obj) = verification.as_object_mut() {
        if let Ok(dry_sha) = sha256_file(dry_wav_path) {
            v_obj.insert(
                "dry_candidate_sha256".into(),
                serde_json::Value::String(dry_sha),
            );
        }
        if let Ok(cues_sha) = sha256_file(cues_json_path) {
            v_obj.insert("cues_sha256".into(), serde_json::Value::String(cues_sha));
        }
    }

    let ab_path = rec.verify_dir.join("ab-original-vs-dry-candidate.wav");
    let ab_handle = if is_regular_non_symlink_file(&ab_path) {
        registry.register(&ab_path)?
    } else {
        dry_handle.clone()
    };
    let wf_full_path = rec.verify_dir.join("waveforms-full.svg");
    let wf_full = if is_regular_non_symlink_file(&wf_full_path) {
        registry.register(&wf_full_path)?
    } else {
        String::new()
    };
    let wf_detail_path = rec.verify_dir.join("waveforms-20-27s.svg");
    let wf_detail = if is_regular_non_symlink_file(&wf_detail_path) {
        Some(registry.register(&wf_detail_path)?)
    } else {
        None
    };
    let sp_full_path = rec.verify_dir.join("spectrograms-full.svg");
    let sp_full = if is_regular_non_symlink_file(&sp_full_path) {
        registry.register(&sp_full_path)?
    } else {
        String::new()
    };
    let sp_detail_path = rec.verify_dir.join("spectrograms-20-27s.svg");
    let sp_detail = if is_regular_non_symlink_file(&sp_detail_path) {
        Some(registry.register(&sp_detail_path)?)
    } else {
        None
    };
    let sp_trans_path = rec.verify_dir.join("spectrograms-25-26s.svg");
    let sp_trans = if is_regular_non_symlink_file(&sp_trans_path) {
        Some(registry.register(&sp_trans_path)?)
    } else {
        None
    };
    let report_md_path = rec.verify_dir.join("report.md");
    let report_markdown = read_bounded_regular_file_to_string(&report_md_path, MAX_REPORT_MD_BYTES)
        .unwrap_or_default();
    let (notes, transition_evidence) = summarize_cues_via_core(cues, Some(cues_json_path));

    Ok(serde_json::json!({
        "id": rec.id,
        "label": rec.label,
        "isReference": rec.is_reference,
        "attribution": if rec.is_reference {
            Some("Built-in deterministic six-note engineering fixture (48 kHz mono)")
        } else {
            None
        },
        "verification": verification,
        "reportMarkdown": report_markdown,
        "files": {
            "sourceWav": source_handle,
            "dryWav": dry_handle,
            "abWav": ab_handle,
            "cuesJson": cues_handle,
            "waveformsFull": wf_full,
            "waveformsDetail": wf_detail,
            "spectrogramsFull": sp_full,
            "spectrogramsDetail": sp_detail,
            "spectrogramsTransition": sp_trans,
        },
        "notes": notes,
        "transitionEvidence": transition_evidence,
        "variants": serde_json::Value::Null,
        "activeDryRunId": active_dry_run_id,
        "headGeneration": rec.head_generation(),
        "stage1Base": stage1_base,
    }))
}

pub(crate) fn build_session_payload(
    rec: &TauriSessionRecord,
    verification: serde_json::Value,
    cues: serde_json::Value,
    registry: &mut ScopedHandleRegistry,
) -> Result<serde_json::Value, TauriError> {
    build_session_payload_for_revision(
        rec,
        RevisionPayloadSpec {
            verification,
            cues,
            dry_wav_path: &rec.dry_wav,
            cues_json_path: &rec.cues_json,
            active_dry_run_id: rec.active_dry_run_id().map(str::to_string),
            stage1_base: None,
        },
        registry,
    )
}
