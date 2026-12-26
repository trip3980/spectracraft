// SPDX-License-Identifier: LicenseRef-MITNC-1.0
use spectracraft_mono::{qa, studio_catalog, Result};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_QA_JSON_BYTES: usize = 16 * 1024 * 1024;

fn read_bounded_json_bytes(path: &Path) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(format!("Path '{}' is not a regular file", path.display()).into());
    }
    if meta.len() > MAX_QA_JSON_BYTES as u64 {
        return Err(format!(
            "JSON file '{}' ({} bytes) exceeds 16 MiB limit",
            path.display(),
            meta.len()
        )
        .into());
    }
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(MAX_QA_JSON_BYTES));
    file.take((MAX_QA_JSON_BYTES as u64).saturating_add(1))
        .read_to_end(&mut buf)?;
    if buf.len() > MAX_QA_JSON_BYTES {
        return Err(format!(
            "JSON file '{}' exceeded 16 MiB limit while reading",
            path.display()
        )
        .into());
    }
    Ok(buf)
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path: PathBuf = parent.join(format!(".{stem}.{}.{nanos}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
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

fn pattern_key(p: studio_catalog::Pattern) -> &'static str {
    match p {
        studio_catalog::Pattern::Omni => "omni",
        studio_catalog::Pattern::WideCardioid => "wide_cardioid",
        studio_catalog::Pattern::Cardioid => "cardioid",
        studio_catalog::Pattern::Supercardioid => "supercardioid",
        studio_catalog::Pattern::Hypercardioid => "hypercardioid",
        studio_catalog::Pattern::Figure8 => "figure8",
    }
}

fn room_preset_key(p: studio_catalog::RoomPreset) -> &'static str {
    match p {
        studio_catalog::RoomPreset::Small => "small",
        studio_catalog::RoomPreset::Medium => "medium",
        studio_catalog::RoomPreset::Large => "large",
        studio_catalog::RoomPreset::Open => "open",
        studio_catalog::RoomPreset::Direct => "direct",
    }
}

fn parse_room_preset(s: &str) -> Result<studio_catalog::RoomPreset> {
    match s.to_ascii_lowercase().as_str() {
        "small" => Ok(studio_catalog::RoomPreset::Small),
        "medium" => Ok(studio_catalog::RoomPreset::Medium),
        "large" => Ok(studio_catalog::RoomPreset::Large),
        "open" | "open_field" => Ok(studio_catalog::RoomPreset::Open),
        "direct" => Ok(studio_catalog::RoomPreset::Direct),
        other => Err(format!(
            "Unrecognized room_preset '{other}'; expected one of small, medium, large, open, open_field, direct"
        )
        .into()),
    }
}

fn parse_pitch_placement_mode(s: &str) -> Result<spectracraft_mono::reperform::PitchPlacementMode> {
    match s.to_ascii_lowercase().as_str() {
        "off" | "a0" => Ok(spectracraft_mono::reperform::PitchPlacementMode::Off),
        "on" | "a1" => Ok(spectracraft_mono::reperform::PitchPlacementMode::On),
        other => Err(format!(
            "Invalid --pitch-placement mode '{other}'; expected 'off' (A0) or 'on' (A1)"
        )
        .into()),
    }
}

fn source_symbol_key(sym: studio_catalog::SourceSymbol) -> &'static str {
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

fn studio_catalogs() -> Result<()> {
    let source_list = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let source_count = source_list.len();
    let sources: Vec<serde_json::Value> = source_list
        .into_iter()
        .enumerate()
        .map(|(index, s)| {
            serde_json::json!({
                "index": index,
                "id": s.id,
                "name": s.name,
                "category": s.category.label(),
                "family": s.family,
                "symbol": source_symbol_key(s.symbol),
                "published_range_hz": s.published_range_hz,
                "published_fundamental_notes": s.published_fundamental_notes,
                "published_practical_range_hz": s.published_practical_range_hz,
                "spectral_regions": {
                    "body_warmth_hz": s.spectral_regions.body_warmth_hz,
                    "presence_attack_hz": s.spectral_regions.presence_attack_hz,
                    "air_high_hz": s.spectral_regions.air_high_hz,
                    "formants_and_resonances_note": s.spectral_regions.formants_and_resonances_note,
                },
                "published_notes": s.published_notes,
                "source_references": s.source_references,
                "uncertainties": s.uncertainties,
                "radiation_label": s.radiation.label(),
                "radiation_alpha": s.radiation.directivity_alpha(),
                "synthesis_model_hint": s.synthesis_model_hint,
                "capability_descriptor": spectracraft_mono::reperform::describe_source_capability(&s),
                "regen_model": {
                    "model_id": s.regen_model.model_id,
                    "model_label": s.regen_model.model_label,
                    "family_kind": s.regen_model.family_kind.id_str(),
                    "analysis_capability": spectracraft_mono::reperform::source_analysis_capability(&s),
                    "analyzer_label": spectracraft_mono::reperform::source_analysis_capability(&s).analyzer_label(),
                    "capability_descriptor": spectracraft_mono::reperform::describe_source_capability(&s),
                    "description": s.regen_model.description,
                    "physics_constraint": {
                        "attack_ms": s.regen_model.family_kind.physics_constraint().attack_ms,
                        "release_ms": s.regen_model.family_kind.physics_constraint().release_ms,
                        "breath_texture_amount": s.regen_model.family_kind.physics_constraint().breath_texture_amount,
                        "dynamic_brightness_amount": s.regen_model.family_kind.physics_constraint().dynamic_brightness_amount,
                        "harmonic_ceiling_hz": s.regen_model.family_kind.physics_constraint().harmonic_ceiling_hz,
                        "resonance_contour_summary": s.regen_model.family_kind.physics_constraint().resonance_contour_summary,
                        "texture_mechanism": s.regen_model.family_kind.physics_constraint().texture_mechanism,
                        "plausibility_note": s.regen_model.family_kind.physics_constraint().plausibility_note,
                    },
                },
            })
        })
        .collect();

    let mics: Vec<serde_json::Value> = studio_catalog::mic_catalog()
        .into_iter()
        .enumerate()
        .map(|(index, m)| {
            let shared_explanation = m.shared_model_explanation();
            let offaxis_json = m.published_offaxis.as_ref().map(|o| {
                serde_json::json!({
                    "freqs_hz": o.freqs_hz,
                    "atten_90deg_db": o.atten_90deg_db,
                    "atten_180deg_db": o.atten_180deg_db,
                })
            });
            serde_json::json!({
                "index": index,
                "id": m.id,
                "brand": m.brand,
                "model": m.model,
                "source_url": m.source_url,
                "transducer": m.transducer.label(),
                "default_pattern": pattern_key(m.pattern),
                "default_pattern_label": m.pattern.label(),
                "published_type": m.published_type,
                "published_patterns": m.published_patterns,
                "published_curves": m.published_curves,
                "published_primary_curve": m.published_primary_curve,
                "published_fr_points": m.published_fr_points,
                "published_offaxis": offaxis_json,
                "published_range_text": m.published_range_text,
                "published_range_hz": m.published_range_hz,
                "published_sensitivity_dbv": m.published_sensitivity_dbv,
                "published_self_noise_dba": m.published_self_noise_dba,
                "published_max_spl_db": m.published_max_spl_db,
                "published_impedance_ohm": m.published_impedance_ohm,
                "published_released_year": m.published_released_year,
                "published_measurement_dist_cm": m.published_measurement_dist_cm,
                "published_power": m.published_power,
                "source_document": m.source_document,
                "uncertainties": m.uncertainties,
                "renderer_profile_id": m.renderer_profile.id(),
                "renderer_profile_description": m.renderer_profile.description(),
                "curve_provenance": m.curve_provenance,
                "published_notes": m.published_notes,
                "shared_model_explanation": shared_explanation,
            })
        })
        .collect();

    let surfaces: Vec<serde_json::Value> = studio_catalog::surface_catalog()
        .into_iter()
        .enumerate()
        .map(|(index, s)| {
            serde_json::json!({
                "index": index,
                "id": s.id,
                "name": s.name,
                "category": s.category,
                "material_type": s.material_type,
                "thickness_mm": s.thickness_mm,
                "assembly": s.assembly,
                "incidence": s.incidence,
                "standard": s.standard,
                "response_kind": s.response_kind,
                "raw_absorption_6band": s.absorption_6band,
                "effective_absorption_6band": s.effective_absorption(),
                "pressure_reflectance_6band": s.pressure_reflectance(),
                "mean_reflectance": s.mean_reflectance(),
                "biot": {
                    "porosity": s.biot.porosity,
                    "airflow_resistivity_pa_s_m2": s.biot.airflow_resistivity_pa_s_m2,
                    "tortuosity": s.biot.tortuosity,
                    "vcl_um": s.biot.vcl_um,
                    "tcl_um": s.biot.tcl_um,
                    "standard_ref": s.biot.standard_ref,
                    "status": s.biot.status,
                },
                "provenance": s.provenance,
                "notes": s.notes,
                "uncertainties": s.uncertainties,
            })
        })
        .collect();

    let presets: Vec<serde_json::Value> = studio_catalog::RoomPreset::ALL
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "key": room_preset_key(p),
                "label": p.label(),
                "dimensions_m": p.dimensions_m(),
                "default_surface_faces": p.default_surface_faces(),
            })
        })
        .collect();

    let patterns: Vec<serde_json::Value> = studio_catalog::Pattern::ALL
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "key": pattern_key(p),
                "label": p.label(),
                "alpha": p.alpha(),
            })
        })
        .collect();

    print_json(&serde_json::json!({
        "bands_hz": studio_catalog::BANDS_HZ,
        "face_labels": studio_catalog::FACE_LABELS,
        "sources": sources,
        "mics": mics,
        "surfaces": surfaces,
        "room_presets": presets,
        "patterns": patterns,
        "loose_profiles": spectracraft_mono::reference_profiles::loose_profile_library(),
        "catalog_provenance": {
            "engine": "spectracraft-mono::studio_catalog (Rust + offline capture-reference)",
            "source_count": source_count,
            "mic_count": studio_catalog::mic_catalog().len(),
            "surface_count": studio_catalog::surface_catalog().len(),
            "mic_archive_note": "972 microphones across 88 brands recovered offline from Mic Archive (939 with digitized curves, 667 with published off-axis polar tables) + 32 architectural 6-band acoustic material profiles in capture-reference. Zero runtime network dependency; published specs/curves are reference only, never measured emulations."
        }
    }))
}

fn parse_finite_f32(val: &serde_json::Value, field: &str) -> Result<f32> {
    let v = val
        .as_f64()
        .ok_or_else(|| format!("{field} must be a finite number"))?;
    if !v.is_finite() {
        return Err(format!("{field} must be a finite number").into());
    }
    Ok(v as f32)
}

fn parse_studio_rig_config(
    cfg: &serde_json::Value,
    sources: &[studio_catalog::SourceEntry],
    mics: &[studio_catalog::MicEntry],
    surfaces: &[studio_catalog::SurfaceEntry],
) -> Result<studio_catalog::StudioRig> {
    if !cfg.is_object() {
        return Err("StudioRig configuration must be a JSON object".into());
    }
    let mut rig = studio_catalog::StudioRig::default();
    if let Some(v) = cfg.get("room_preset") {
        let p = v.as_str().ok_or("room_preset must be a string")?;
        rig.apply_preset(parse_room_preset(p)?);
    }
    if let Some(v) = cfg.get("dimensions_m") {
        let dims = v
            .as_array()
            .ok_or("dimensions_m must be an array of 3 finite numbers")?;
        if dims.len() != 3 {
            return Err("dimensions_m must contain exactly 3 finite numbers".into());
        }
        rig.dimensions_m = [
            parse_finite_f32(&dims[0], "dimensions_m[0]")?,
            parse_finite_f32(&dims[1], "dimensions_m[1]")?,
            parse_finite_f32(&dims[2], "dimensions_m[2]")?,
        ];
    }
    if let Some(v) = cfg.get("source_index") {
        let idx = v
            .as_u64()
            .ok_or("source_index must be a non-negative integer")?;
        rig.source_index = idx as usize;
    }
    if let Some(v) = cfg.get("source_offset_m") {
        let off = v
            .as_array()
            .ok_or("source_offset_m must be an array of 3 finite numbers")?;
        if off.len() != 3 {
            return Err("source_offset_m must contain exactly 3 finite numbers".into());
        }
        rig.source_offset_m = [
            parse_finite_f32(&off[0], "source_offset_m[0]")?,
            parse_finite_f32(&off[1], "source_offset_m[1]")?,
            parse_finite_f32(&off[2], "source_offset_m[2]")?,
        ];
    }
    if let Some(v) = cfg.get("source_lock_center_xy") {
        rig.source_lock_center_xy = v
            .as_bool()
            .ok_or("source_lock_center_xy must be a boolean")?;
    }
    if let Some(v) = cfg.get("source_lock_height_5ft") {
        rig.source_lock_height_5ft = v
            .as_bool()
            .ok_or("source_lock_height_5ft must be a boolean")?;
    }
    if let Some(v) = cfg.get("surface_faces") {
        let faces = v
            .as_array()
            .ok_or("surface_faces must be an array of 6 non-negative integers")?;
        if faces.len() != 6 {
            return Err("surface_faces must contain exactly 6 surface indices".into());
        }
        for (i, f) in faces.iter().enumerate() {
            let sidx = f
                .as_u64()
                .ok_or("surface_faces entries must be non-negative integers")?;
            rig.surface_faces[i] = sidx as usize;
        }
    }
    if let Some(v) = cfg.get("temperature_c") {
        rig.temperature_c = parse_finite_f32(v, "temperature_c")?;
    }
    if let Some(v) = cfg.get("mics") {
        let mic_arr = v
            .as_array()
            .ok_or("mics must be an array of mic slot objects")?;
        if mic_arr.is_empty() {
            return Err("StudioRig.mics cannot be empty (at least 1 mic slot is required)".into());
        }
        if mic_arr.len() > studio_catalog::StudioRig::MAX_MIC_SLOTS {
            return Err(format!(
                "StudioRig.mics has {} slots, exceeding maximum {}",
                mic_arr.len(),
                studio_catalog::StudioRig::MAX_MIC_SLOTS
            )
            .into());
        }
        let mut parsed = Vec::with_capacity(mic_arr.len());
        for (mi, mv) in mic_arr.iter().enumerate() {
            if !mv.is_object() {
                return Err(format!("mics[{mi}] must be a JSON object").into());
            }
            let mut slot = studio_catalog::MicSlot::sm7_baseline();
            if let Some(lv) = mv.get("label") {
                if !lv.is_null() {
                    slot.label = lv
                        .as_str()
                        .ok_or_else(|| format!("mics[{mi}].label must be a string"))?
                        .to_owned();
                } else {
                    slot.label = format!("Mic {}", mi + 1);
                }
            } else {
                slot.label = format!("Mic {}", mi + 1);
            }
            if let Some(ci_val) = mv.get("catalog_index") {
                let ci = ci_val.as_u64().ok_or_else(|| {
                    format!("mics[{mi}].catalog_index must be a non-negative integer")
                })?;
                slot.catalog_index = ci as usize;
            }
            if let Some(pv) = mv.get("pattern_override") {
                if pv.is_null() {
                    slot.pattern_override = None;
                } else {
                    let ps = pv.as_str().ok_or_else(|| {
                        format!("mics[{mi}].pattern_override must be a string or null")
                    })?;
                    let pat = parse_pattern(ps).ok_or_else(|| {
                        format!(
                            "Unrecognized mics[{mi}].pattern_override '{ps}'; expected omni, wide_cardioid, cardioid, supercardioid, hypercardioid, or figure8"
                        )
                    })?;
                    slot.pattern_override = Some(pat);
                }
            }
            if let Some(ov) = mv.get("offset_m") {
                let off = ov.as_array().ok_or_else(|| {
                    format!("mics[{mi}].offset_m must be an array of 3 finite numbers")
                })?;
                if off.len() != 3 {
                    return Err("mic offset_m must contain exactly 3 finite numbers".into());
                }
                slot.offset_m = [
                    parse_finite_f32(&off[0], "mic offset_m[0]")?,
                    parse_finite_f32(&off[1], "mic offset_m[1]")?,
                    parse_finite_f32(&off[2], "mic offset_m[2]")?,
                ];
            }
            if let Some(aim) = mv.get("aim") {
                if !aim.is_object() {
                    return Err(format!("mics[{mi}].aim must be a JSON object").into());
                }
                if let Some(v) = aim.get("tilt_x_deg") {
                    slot.aim.tilt_x_deg = parse_finite_f32(v, "aim.tilt_x_deg")?;
                }
                if let Some(v) = aim.get("roll_y_deg") {
                    slot.aim.roll_y_deg = parse_finite_f32(v, "aim.roll_y_deg")?;
                }
                if let Some(v) = aim.get("heading_z_deg") {
                    slot.aim.heading_z_deg = parse_finite_f32(v, "aim.heading_z_deg")?;
                }
                if let Some(v) = aim.get("follow_source") {
                    slot.aim.follow_source = v
                        .as_bool()
                        .ok_or_else(|| format!("mics[{mi}].aim.follow_source must be a boolean"))?;
                }
            }
            if let Some(en_val) = mv.get("enabled") {
                slot.enabled = en_val
                    .as_bool()
                    .ok_or_else(|| format!("mics[{mi}].enabled must be a boolean"))?;
            }
            parsed.push(slot);
        }
        rig.mics = parsed;
    }
    if let Some(v) = cfg.get("selected_mic") {
        let sel = v
            .as_u64()
            .ok_or("selected_mic must be a non-negative integer")?;
        rig.selected_mic = sel as usize;
    }
    rig.validate(sources.len(), mics.len(), surfaces.len())?;
    rig.clamp_all();
    Ok(rig)
}

fn studio_analysis(config_path: &Path) -> Result<()> {
    let cfg: serde_json::Value = serde_json::from_reader(std::fs::File::open(config_path)?)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig = parse_studio_rig_config(&cfg, &sources, &mics, &surfaces)?;
    let analysis =
        spectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
    print_json(&analysis)
}

fn studio_capture(input: &Path, config_path: &Path, out: &Path) -> Result<()> {
    let (spec, samples) = qa::read_audio(input)?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for studio-capture".into());
    }
    let cfg: serde_json::Value = serde_json::from_reader(std::fs::File::open(config_path)?)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig = parse_studio_rig_config(&cfg, &sources, &mics, &surfaces)?;

    let max_order = match cfg.get("max_order") {
        Some(v) => {
            let raw = v.as_i64().ok_or("max_order must be an integer in 0..=4")?;
            if !(0..=4).contains(&raw) {
                return Err(format!("max_order must be in 0..=4, got {raw}").into());
            }
            raw as i32
        }
        None => 4,
    };

    // Render all enabled mic slots with physical arrival delay + inverse-distance attenuation +
    // un-truncated room decay tail. If every mic slot is disabled, emit explicit silence.
    let active_indices: Vec<usize> = rig
        .mics
        .iter()
        .enumerate()
        .filter(|(_, m)| m.enabled)
        .map(|(i, _)| i)
        .collect();

    let mut primary_plan = studio_catalog::capture_paths_6band(
        &rig,
        &sources,
        &mics,
        &surfaces,
        max_order,
        studio_catalog::Timing::Physical,
    );
    let mut mixed = if active_indices.is_empty() {
        vec![0.0_f32; samples.len()]
    } else {
        let mut rendered_slots: Vec<Vec<f32>> = Vec::with_capacity(active_indices.len());
        let mut max_len = samples.len();
        for (k, &mi) in active_indices.iter().enumerate() {
            let mut slot_rig = rig.clone();
            slot_rig.selected_mic = mi;
            let plan = studio_catalog::capture_paths_6band(
                &slot_rig,
                &sources,
                &mics,
                &surfaces,
                max_order,
                studio_catalog::Timing::Physical,
            );
            if k == 0 || mi == rig.selected_mic {
                primary_plan = plan;
            }
            let rendered = spectracraft_mono::capture::render_studio_rig_with_tail_order(
                &samples,
                spec.sample_rate,
                &slot_rig,
                &sources,
                &mics,
                &surfaces,
                true,
                max_order,
            );
            max_len = max_len.max(rendered.len());
            rendered_slots.push(rendered);
        }
        let mut sum = vec![0.0_f32; max_len];
        let inv_count = 1.0 / (rendered_slots.len() as f32);
        for rendered in rendered_slots {
            for (dst, &v) in sum.iter_mut().zip(rendered.iter()) {
                *dst += v * inv_count;
            }
        }
        sum
    };

    // Write captured WAV as 32-bit float atomically via craft-atomic (lossless, preserves headroom)
    let mut peak = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    for s in &mut mixed {
        if !s.is_finite() {
            *s = 0.0;
        }
        peak = peak.max(f64::from(*s).abs());
        sq_sum += f64::from(*s) * f64::from(*s);
    }
    spectracraft_mono::pipeline::write_wav_f32_atomic(out, spec.sample_rate, &mixed)?;

    let sha256 = spectracraft_mono::digest::sha256(&std::fs::read(out)?);
    let rms = (sq_sum / mixed.len().max(1) as f64).sqrt();
    let peak_dbfs = if peak > 1e-12 {
        Some(20.0 * peak.log10())
    } else {
        None
    };
    let rms_dbfs = if rms > 1e-12 {
        Some(20.0 * rms.log10())
    } else {
        None
    };

    let active_mic = rig.active_mic();
    let eff_pat = active_mic.effective_pattern(&mics);
    let eff_faces: Vec<serde_json::Value> = (0..6)
        .map(|f| {
            let active = match rig.room_preset {
                studio_catalog::RoomPreset::Direct => false,
                studio_catalog::RoomPreset::Open => f == 4,
                _ => true,
            };
            let s = &surfaces[rig.surface_faces[f]];
            serde_json::json!({
                "face": studio_catalog::FACE_LABELS[f],
                "active": active,
                "surface_index": rig.surface_faces[f],
                "surface_name": s.name,
                "raw_absorption_6band": s.absorption_6band,
                "effective_absorption_6band": s.effective_absorption(),
                "pressure_reflectance_6band": s.pressure_reflectance(),
            })
        })
        .collect();

    let acoustic_analysis =
        spectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);

    print_json(&serde_json::json!({
        "sha256": sha256,
        "samples": mixed.len(),
        "sample_rate": spec.sample_rate,
        "peak_dbfs": peak_dbfs,
        "rms_dbfs": rms_dbfs,
        "speed_of_sound_mps": primary_plan.speed_of_sound_mps,
        "distance_m": primary_plan.distance_m,
        "direct_delay_ms": primary_plan.direct_arrival_s * 1000.0,
        "direct_pickup_gain": primary_plan.direct_pickup_gain,
        "first_reflection_ms": primary_plan.first_reflection_s.map(|s| s * 1000.0),
        "last_path_ms": primary_plan.last_path_s * 1000.0,
        "path_count": primary_plan.paths.len(),
        "six_band_drr_db": primary_plan.six_band_drr_db,
        "source_pos_m": rig.source_pos_m(),
        "active_mic_pattern": pattern_key(eff_pat),
        "active_mic_pattern_label": eff_pat.label(),
        "effective_faces": eff_faces,
        "room_preset": room_preset_key(rig.room_preset),
        "acoustic_analysis": acoustic_analysis,
    }))
}

fn render_dry_source(
    cues_path: &Path,
    source_index: usize,
    out: &Path,
    voicing_path: Option<&Path>,
) -> Result<()> {
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let source = studio_catalog::get_validated_source(&sources, source_index)?;
    let idx = source_index;
    let file = std::fs::File::open(cues_path)?;
    if file.metadata()?.len() > 16 * 1024 * 1024 {
        return Err("Cue file is too large".into());
    }
    let performance: spectracraft_mono::reperform::Performance =
        serde_json::from_reader(std::io::BufReader::new(file))?;
    performance.validate_source_free_packet()?;
    let voicing: spectracraft_mono::reperform::VoicingControls = match voicing_path {
        Some(p) => serde_json::from_reader(std::fs::File::open(p)?)?,
        None => spectracraft_mono::reperform::VoicingControls::default(),
    };
    let samples = performance.synthesize_dry_for_source_with_voicing(source, &voicing)?;
    let summary =
        spectracraft_mono::reperform::measure_spectral_summary(&samples, performance.rate());
    let sha256 = spectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out,
        performance.rate(),
        &samples,
    )?
    .sha256;
    let cues_sha256 = performance.evidence_sha256()?;
    let analysis_cap = spectracraft_mono::reperform::source_analysis_capability(source);
    print_json(&serde_json::json!({
        "sha256": sha256,
        "cues_sha256": cues_sha256,
        "source_index": idx,
        "source_id": source.id,
        "source_name": source.name,
        "synthesis_model_hint": source.synthesis_model_hint,
        "regen_model_id": source.regen_model.model_id,
        "regen_model_label": source.regen_model.model_label,
        "analysis_capability": analysis_cap,
        "analyzer_label": analysis_cap.analyzer_label(),
        "voicing": voicing,
        "original_audio_opened": false,
        "samples": samples.len(),
        "sample_rate": performance.rate(),
        "note_count": performance.notes().len(),
        "spectral": summary,
    }))
}

/// Stage 2 — Surgical Region Editing on the cached dry take.
fn dry_region_edit(
    cues_path: &Path,
    cached_dry_path: &Path,
    cfg_path: &Path,
    out_edited: &Path,
    out_before: &Path,
    out_after: &Path,
) -> Result<()> {
    let (spec, cached_dry) = qa::read_audio(cached_dry_path)?;
    if spec.channels != 1 {
        return Err("Expected mono cached dry WAV for dry-region-edit".into());
    }
    let cues_bytes = read_bounded_json_bytes(cues_path)?;
    let performance: spectracraft_mono::reperform::Performance =
        serde_json::from_slice(&cues_bytes)?;
    performance.validate_source_free_packet()?;
    let cfg_bytes = read_bounded_json_bytes(cfg_path)?;
    let cfg: serde_json::Value = serde_json::from_slice(&cfg_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let default_idx = studio_catalog::default_unspecified_source_index(&sources);
    let source_idx = match cfg.get("source_index") {
        Some(v) => v
            .as_u64()
            .ok_or("source_index in dry-region-edit config must be a non-negative integer")?
            as usize,
        None => default_idx,
    };
    let source = studio_catalog::get_validated_source(&sources, source_idx)?;
    let voicing: spectracraft_mono::reperform::VoicingControls = match cfg.get("voicing") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid voicing object in dry-region-edit config: {e}"))?,
        _ => spectracraft_mono::reperform::VoicingControls::default(),
    };
    let edit_val = cfg.get("edit").cloned().unwrap_or(cfg.clone());
    let edit: spectracraft_mono::region_edit::DryRegionEdit = serde_json::from_value(edit_val)?;

    let res = spectracraft_mono::region_edit::apply_dry_region_edit(
        &cached_dry,
        &performance,
        source,
        &voicing,
        &edit,
    )?;

    let edited_sha256 = spectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out_edited,
        spec.sample_rate,
        &res.edited_dry,
    )?
    .sha256;
    let before_sha256 = spectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out_before,
        spec.sample_rate,
        &res.before_slice,
    )?
    .sha256;
    let after_sha256 = spectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out_after,
        spec.sample_rate,
        &res.after_slice,
    )?
    .sha256;
    let spectral =
        spectracraft_mono::reperform::measure_spectral_summary(&res.edited_dry, spec.sample_rate);

    print_json(&serde_json::json!({
        "edited_sha256": edited_sha256,
        "before_slice_sha256": before_sha256,
        "after_slice_sha256": after_sha256,
        "start_sample": res.start_sample,
        "end_sample": res.end_sample,
        "crossfade_samples": res.crossfade_samples,
        "affected_notes": res.affected_notes,
        "effective_action": res.effective_action,
        "unresolved_note": res.unresolved_note,
        "outside_bit_identical": res.outside_bit_identical,
        "original_audio_opened": false,
        "sample_rate": spec.sample_rate,
        "samples": res.edited_dry.len(),
        "spectral": spectral,
    }))
}

/// Stages 3, 4, 5 — Independently bypassable post-dry pipeline (Mic, Space/Room, Plugin Slot).
fn pipeline_render(cached_dry_path: &Path, cfg_path: &Path, out: &Path) -> Result<()> {
    let (spec, cached_dry) = qa::read_audio(cached_dry_path)?;
    if spec.channels != 1 {
        return Err("Expected mono cached dry WAV for pipeline-render".into());
    }
    let cfg_bytes = read_bounded_json_bytes(cfg_path)?;
    let cfg: serde_json::Value = serde_json::from_slice(&cfg_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig_val = cfg.get("rig").unwrap_or(&cfg);
    let rig = parse_studio_rig_config(rig_val, &sources, &mics, &surfaces)?;
    let mic_enabled = match cfg.get("mic_enabled") {
        Some(v) => v.as_bool().ok_or("mic_enabled must be a boolean")?,
        None => false,
    };
    let room_enabled = match cfg.get("room_enabled") {
        Some(v) => v.as_bool().ok_or("room_enabled must be a boolean")?,
        None => false,
    };
    let plugin_slot: spectracraft_mono::pipeline::PluginSlotConfig = match cfg.get("plugin_slot") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid plugin_slot object in pipeline-render config: {e}"))?,
        _ => spectracraft_mono::pipeline::PluginSlotConfig::default(),
    };

    let preamp_drive = match cfg.get("preamp_drive") {
        Some(v) => {
            let d = v.as_f64().ok_or("preamp_drive must be a finite number")?;
            if !d.is_finite() {
                return Err("preamp_drive must be a finite number".into());
            }
            d
        }
        None => 0.0,
    };
    let pipe_cfg = spectracraft_mono::pipeline::PostDryPipelineConfig {
        mic_enabled,
        room_enabled,
        rig: rig.clone(),
        plugin_slot,
        preamp_drive,
    };

    let out_res = spectracraft_mono::pipeline::run_post_dry_pipeline(
        &cached_dry,
        spec.sample_rate,
        &pipe_cfg,
        &sources,
        &mics,
        &surfaces,
    );
    let wav_sha256 = spectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out,
        spec.sample_rate,
        &out_res.samples,
    )?
    .sha256;
    let spectral =
        spectracraft_mono::reperform::measure_spectral_summary(&out_res.samples, spec.sample_rate);
    let acoustic_analysis =
        spectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);

    print_json(&serde_json::json!({
        "wav_sha256": wav_sha256,
        "samples": out_res.samples.len(),
        "sample_rate": spec.sample_rate,
        "summary": out_res.summary,
        "spectral": spectral,
        "acoustic_analysis": acoustic_analysis,
    }))
}

/// Complete shape-guided synthesis from extracted cues + Capture Lab prompt ONLY.
/// Original WAV is never opened or blended: cues -> source-voiced dry -> optional stages 3/4/5.
fn studio_prompt_render(cues_path: &Path, config_path: &Path, out: &Path) -> Result<()> {
    let cues_bytes = read_bounded_json_bytes(cues_path)?;
    let shape_sha256 = spectracraft_mono::digest::sha256(&cues_bytes);
    let performance: spectracraft_mono::reperform::Performance =
        serde_json::from_slice(&cues_bytes)?;
    performance.validate_source_free_packet()?;
    let cfg_bytes = read_bounded_json_bytes(config_path)?;
    let cfg: serde_json::Value = serde_json::from_slice(&cfg_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig = parse_studio_rig_config(&cfg, &sources, &mics, &surfaces)?;
    let voicing: spectracraft_mono::reperform::VoicingControls = match cfg.get("voicing") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid voicing object in studio-prompt-render config: {e}"))?,
        _ => spectracraft_mono::reperform::VoicingControls::default(),
    };
    let mic_enabled = match cfg.get("mic_enabled") {
        Some(v) => v.as_bool().ok_or("mic_enabled must be a boolean")?,
        None => true,
    };
    let room_enabled = match cfg.get("room_enabled") {
        Some(v) => v.as_bool().ok_or("room_enabled must be a boolean")?,
        None => true,
    };
    let plugin_slot: spectracraft_mono::pipeline::PluginSlotConfig = match cfg.get("plugin_slot") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone()).map_err(|e| {
            format!("Invalid plugin_slot object in studio-prompt-render config: {e}")
        })?,
        _ => spectracraft_mono::pipeline::PluginSlotConfig::default(),
    };

    let source = studio_catalog::get_validated_source(&sources, rig.source_index)?;
    let dry_samples = performance.synthesize_dry_for_source_with_voicing(source, &voicing)?;

    let preamp_drive = match cfg.get("preamp_drive") {
        Some(v) => {
            let d = v.as_f64().ok_or("preamp_drive must be a finite number")?;
            if !d.is_finite() {
                return Err("preamp_drive must be a finite number".into());
            }
            d
        }
        None => 0.0,
    };
    let pipe_cfg = spectracraft_mono::pipeline::PostDryPipelineConfig {
        mic_enabled,
        room_enabled,
        rig: rig.clone(),
        plugin_slot,
        preamp_drive,
    };
    let pipe_out = spectracraft_mono::pipeline::run_post_dry_pipeline(
        &dry_samples,
        performance.rate(),
        &pipe_cfg,
        &sources,
        &mics,
        &surfaces,
    );

    let captured_sha256 = spectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out,
        performance.rate(),
        &pipe_out.samples,
    )?
    .sha256;
    let acoustic_analysis =
        spectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
    let spectral = spectracraft_mono::reperform::measure_spectral_summary(
        &pipe_out.samples,
        performance.rate(),
    );

    print_json(&serde_json::json!({
        "shape_sha256": shape_sha256,
        "dry_sha256": pipe_out.summary.dry_sha256,
        "captured_sha256": captured_sha256,
        "original_audio_opened": false,
        "source_index": rig.source_index,
        "source_name": source.name,
        "voicing": voicing,
        "pipeline_summary": pipe_out.summary,
        "samples": pipe_out.samples.len(),
        "sample_rate": performance.rate(),
        "note_count": performance.notes().len(),
        "spectral": spectral,
        "acoustic_analysis": acoustic_analysis,
    }))
}

fn reference_shape(input_wav: &Path, cues_path: &Path, source_idx: Option<usize>) -> Result<()> {
    let (spec, samples) = qa::read_audio(input_wav)?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for reference-shape".into());
    }
    let performance: spectracraft_mono::reperform::Performance =
        serde_json::from_reader(std::fs::File::open(cues_path)?)?;
    performance.validate_source_free_packet()?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let selected = match source_idx {
        Some(i) => Some(studio_catalog::get_validated_source(&sources, i)?),
        None => None,
    };
    let shape = spectracraft_mono::shape_profile::extract_reference_shape(
        &samples,
        spec.sample_rate,
        &performance,
        selected,
    )?;
    print_json(&shape)
}

fn fixture(out: &Path) -> Result<()> {
    let (samples, mut meta) = qa::six_note();
    qa::write_wav_new_i16(48000, &samples, out)?;
    meta["sha256"] = spectracraft_mono::digest::sha256(&std::fs::read(out)?).into();
    print_json(&meta)
}

fn gap_grid(input: &Path) -> Result<()> {
    let (spec, samples) = qa::read_audio(input)?;
    let channels = spec.channels as usize;
    let frames = samples.len() / channels;
    let mut rows = Vec::new();
    for fraction in [0.17, 0.29, 0.41, 0.53, 0.67, 0.79] {
        for ms in [0.5, 2., 4.] {
            let start = (frames as f64 * fraction) as usize;
            let end = (start + (spec.sample_rate as f64 * ms / 1000.).round() as usize).min(frames);
            let mut damaged = samples.clone();
            damaged[start * channels..end * channels].fill(0.);
            let (rendered, status) = spectracraft_mono::gap::fill(
                &damaged,
                spec.sample_rate,
                channels,
                start,
                end,
                true,
            );
            if rendered[..start * channels] != damaged[..start * channels]
                || rendered[end * channels..] != damaged[end * channels..]
            {
                return Err("Out-of-gap mutation".into());
            }
            if status != "filled" && rendered != damaged {
                return Err("Declined patch changed".into());
            }
            let reference = &samples[start * channels..end * channels];
            let before = reference.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
            let after = rendered[start * channels..end * channels]
                .iter()
                .zip(reference)
                .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
                .sum::<f64>();
            rows.push(serde_json::json!({
                "start_frame": start, "ms": ms, "decision": status,
                "error_reduction_db": (before > 0.).then(|| 10. * (before / after.max(1e-30)).log10())
            }));
        }
    }
    print_json(&rows)
}

fn preflight(root: &Path) -> Result<()> {
    let commands = [
        vec![
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--no-deps",
        ],
        vec![
            "tree",
            "--locked",
            "--offline",
            "--no-default-features",
            "-e",
            "normal,build",
        ],
        vec![
            "check",
            "--locked",
            "--offline",
            "--lib",
            "--no-default-features",
        ],
    ];
    let mut checks = Vec::new();
    for args in commands {
        let result = std::process::Command::new("cargo")
            .args(&args)
            .current_dir(root)
            .output();
        checks.push(match result {
            Ok(process) => serde_json::json!({
                "command": args, "passed": process.status.success(),
                "stdout": String::from_utf8_lossy(&process.stdout),
                "stderr": String::from_utf8_lossy(&process.stderr)
            }),
            Err(error) => {
                serde_json::json!({"command": args, "passed": false, "error": error.to_string()})
            }
        });
    }
    let passed = checks.iter().all(|value| value["passed"] == true);
    print_json(&serde_json::json!({
        "checks": checks, "native_device_smoke": "not run", "windows": "not verified",
        "advisories": "not checked", "audio_quality": "not assessed"
    }))?;
    std::io::stdout().flush()?;
    if !passed {
        return Err("Preflight failed".into());
    }
    Ok(())
}

fn technical_report_cmd(
    before_wav: &Path,
    after_wav: &Path,
    out_json: &Path,
    title: &str,
    pipeline_label: &str,
) -> Result<()> {
    let (sb, before_raw) = qa::read_audio(before_wav)?;
    let (sa, after_raw) = qa::read_audio(after_wav)?;
    let fold_mono = |spec: hound::WavSpec, buf: Vec<f32>| -> Vec<f32> {
        let ch = usize::from(spec.channels.max(1));
        if ch == 1 {
            buf
        } else {
            buf.chunks_exact(ch)
                .map(|frame| frame.iter().copied().sum::<f32>() / ch as f32)
                .collect()
        }
    };
    if sb.sample_rate != sa.sample_rate {
        return Err(format!(
            "Sample rate mismatch: before {} Hz vs after {} Hz",
            sb.sample_rate, sa.sample_rate
        )
        .into());
    }
    let before = fold_mono(sb, before_raw);
    let after = fold_mono(sa, after_raw);
    let report = spectracraft_mono::technical_report::build_technical_report(
        &before,
        &after,
        sb.sample_rate,
        title,
        pipeline_label,
    )?;
    let json_bytes = serde_json::to_vec_pretty(&report)?;
    spectracraft_mono::report_export::atomic_write_bytes(out_json, &json_bytes)?;
    print_json(&report)
}

fn export_report_cmd(report_json: &Path, out_path: &Path, format: &str) -> Result<()> {
    let report: spectracraft_mono::technical_report::TechnicalReport =
        serde_json::from_reader(std::fs::File::open(report_json)?)?;
    let receipt = spectracraft_mono::report_export::export_report(&report, out_path, format)?;
    print_json(&receipt)
}

#[allow(clippy::too_many_arguments)]
fn export_daw_cmd(
    target_id: &str,
    dry_wav: &Path,
    final_wav: &Path,
    out_dir: &Path,
    cues_json: Option<&Path>,
    title: &str,
    bit_depth_raw: &str,
    engine_state_json: Option<&Path>,
) -> Result<()> {
    let target =
        spectracraft_mono::daw_bridge::EditorTarget::from_id(target_id).ok_or_else(|| {
            format!(
            "Unsupported DAW target '{target_id}' (expected audition, logic, daw, or soundcraft)"
        )
        })?;
    let bit_depth = spectracraft_mono::daw_bridge::ExportBitDepth::from_id(bit_depth_raw)
        .ok_or_else(|| format!("Unsupported bit depth '{bit_depth_raw}' (expected 24 or 32)"))?;

    let (dry_spec, dry_samples) = qa::read_audio(dry_wav)?;
    if dry_spec.channels != 1 {
        return Err("Expected mono dry WAV for DAW interchange export".into());
    }
    let (final_spec, final_samples) = qa::read_audio(final_wav)?;
    if final_spec.channels != 1 {
        return Err("Expected mono final WAV for DAW interchange export".into());
    }
    if dry_spec.sample_rate != final_spec.sample_rate {
        return Err(format!(
            "Sample rate mismatch: dry {} Hz vs final {} Hz",
            dry_spec.sample_rate, final_spec.sample_rate
        )
        .into());
    }

    let markers = if let Some(cues_path) = cues_json {
        let perf: spectracraft_mono::reperform::Performance =
            serde_json::from_reader(std::fs::File::open(cues_path)?)?;
        perf.validate_source_free_packet()?;
        spectracraft_mono::daw_bridge::markers_from_performance(&perf)
    } else {
        Vec::new()
    };

    // Never fabricate a default AudioPipelineEngine snapshot when actual render state is absent.
    let loaded_snapshot: Option<spectracraft_mono::pipeline::EngineStateSnapshot> =
        if let Some(state_path) = engine_state_json {
            let raw = std::fs::read_to_string(state_path)?;
            let mut validator =
                spectracraft_mono::pipeline::AudioPipelineEngine::new(dry_spec.sample_rate)?;
            validator.import_state_json(raw.as_bytes())?;
            Some(validator.snapshot_state())
        } else {
            None
        };
    let stems = [
        spectracraft_mono::daw_bridge::StemTrack {
            name: "Dry Take (Stage 1)",
            slug: "dry-take",
            samples: &dry_samples,
        },
        spectracraft_mono::daw_bridge::StemTrack {
            name: "Final Take (Stages 3-5)",
            slug: "final-take",
            samples: &final_samples,
        },
    ];
    let req = spectracraft_mono::daw_bridge::InterchangeExportRequest {
        session_title: title,
        sample_rate: dry_spec.sample_rate,
        bit_depth,
        target,
        stems: &stems,
        markers: &markers,
        engine_state: loaded_snapshot.as_ref(),
        source_signature_note: if loaded_snapshot.is_none() {
            Some("Engine state snapshot was not supplied for this export; no default engine state was fabricated.")
        } else {
            None
        },
    };
    let receipt = spectracraft_mono::daw_bridge::export_for_editor(out_dir, &req)?;
    print_json(&receipt)
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["guitar-boundaries",root] => {let result=qa::guitar_boundaries(Path::new(root))?;print_json(&result)?;if result["passed"]!=true{return Err("Archived boundary parity failed".into());}Ok(())}
        ["guitar-legacy",root] => print_json(&qa::guitar_legacy(Path::new(root))?),
        ["guitar-verify",input,out] => print_json(&qa::guitar_verify(Path::new(input),Path::new(out))?),
        ["guitar-verify",input,out,source_idx] => print_json(&qa::verify_for_source(Path::new(input),Path::new(out),Some(source_idx.parse()?))?),
        ["analyze-source-cues",input,source_idx,out_cues] => print_json(&qa::analyze_for_source_wav(Path::new(input),source_idx.parse()?,Path::new(out_cues),None)?),
        ["analyze-source-cues",input,source_idx,out_cues,reuse_guitar] => print_json(&qa::analyze_for_source_wav(Path::new(input),source_idx.parse()?,Path::new(out_cues),Some(Path::new(reuse_guitar)))?),
        ["guitar-variants",input,cues,out,selection] => print_json(&qa::export_guitar_variants(Path::new(input),Path::new(cues),Path::new(out),selection,spectracraft_mono::capture::DryReviewStatus::NotReviewed)?),
        ["guitar-variants",input,cues,out,selection,"--human-approved"] => print_json(&qa::export_guitar_variants(Path::new(input),Path::new(cues),Path::new(out),selection,spectracraft_mono::capture::DryReviewStatus::ApprovedByHuman)?),
        ["guitar-pitch-check",reference,candidate,start_s,end_s] => print_json(&qa::guitar_pitch_check(Path::new(reference),Path::new(candidate),start_s.parse()?,end_s.parse()?)?),
        ["cue-passes",input,out] => print_json(&qa::cue_passes(Path::new(input),Path::new(out))?),
        ["verify-corpus",prior,independent,six] => {
            let load=|path:&str|->Result<serde_json::Value>{Ok(serde_json::from_reader(std::fs::File::open(path)?)?)};
            let result=spectracraft_mono::metrics::verify_corpus_reports(&load(prior)?,&load(independent)?,&load(six)?)?;
            print_json(&result)?;if result["passed"]!=true{return Err("Frozen corpus acceptance failed".into());}Ok(())
        }
        ["verify-flute",input] => {
            let report=serde_json::from_reader(std::fs::File::open(input)?)?;
            let result=spectracraft_mono::metrics::verify_flute_report(&report)?;
            print_json(&result)?;if result["passed"]!=true{return Err("Frozen flute acceptance failed".into());}Ok(())
        }
        ["flute-layers",input] => print_json(&qa::flute_layers(Path::new(input))?),
        ["faint-export",input,out] => print_json(&qa::faint_export(Path::new(input),Path::new(out))?),
        ["cutoff-export",input,out] => print_json(&qa::cutoff_export(Path::new(input),Path::new(out))?),
        ["flute-faint",input] => {let r=qa::flute_faint(Path::new(input))?;print_json(&r)?;if r["passed"]!=true{return Err("Frozen faint-ridge acceptance failed".into());}Ok(())},
        ["flute-cutoffs",input] => print_json(&qa::flute_cutoffs(Path::new(input))?),
        ["flute-trace",input] => print_json(&qa::flute_trace(Path::new(input))?),
        ["gesture",input,out] => print_json(&qa::gesture(Path::new(input),Path::new(out))?),
        ["accent-figure",input,out] => print_json(&spectracraft_mono::figures::accent(Path::new(input),Path::new(out))?),
        #[cfg(feature="bench")]
        ["reference-match",input,out] => print_json(&spectracraft_mono::room_bench::reference_match(Path::new(input),Path::new(out))?),
        #[cfg(feature="bench")]
        ["response-figure",out] => spectracraft_mono::room_bench::response_figure(Path::new(out)),
        #[cfg(feature="bench")]
        ["reference-figures",input,out] => spectracraft_mono::room_bench::reference_figures(Path::new(input),Path::new(out)),
        #[cfg(feature="bench")]
        ["capture-figures",root] => print_json(&spectracraft_mono::room_bench::capture_figures(Path::new(root))?),
        #[cfg(feature="bench")]
        ["capture-experiments",input,out] => print_json(&spectracraft_mono::room_bench::capture_experiments(Path::new(input),Path::new(out))?),
        #[cfg(feature="bench")]
        ["masked-holdout",root] => print_json(&spectracraft_mono::bench::masked_holdout(Path::new(root))?),
        #[cfg(feature="bench")]
        ["smoke-export",root,out] => print_json(&spectracraft_mono::bench::smoke_export(Path::new(root),Path::new(out))?),
        #[cfg(feature="bench")]
        ["smoke",root] => print_json(&spectracraft_mono::bench::smoke(Path::new(root))?),
        #[cfg(feature="bench")]
        ["round2",root] => print_json(&spectracraft_mono::bench::round2(Path::new(root))?),
        #[cfg(feature="bench")]
        ["sampler-run",root,out,mode] => print_json(&spectracraft_mono::bench::sampler_run(Path::new(root),Path::new(out),mode)?),
        #[cfg(feature="bench")]
        ["round3",root] => print_json(&spectracraft_mono::bench::round3(Path::new(root))?),
        #[cfg(feature="bench")]
        ["six-samples",root] => print_json(&spectracraft_mono::bench::six_samples(Path::new(root))?),
        #[cfg(feature="bench")]
        ["independent",root] => print_json(&spectracraft_mono::bench::independent(Path::new(root))?),
        ["gap-corpus", input] => print_json(&qa::gap_corpus(Path::new(input))?),
        ["gap-grid", input] => gap_grid(Path::new(input)),
        ["engineering", input] => print_json(&qa::engineering_checks(Path::new(input))?),
        ["preflight", root] => preflight(Path::new(root)),
        ["preflight", root, platform, desktop, advisories] => {
            let desktop_flag = match *desktop {
                "desktop" => true,
                "no-desktop" | "core" | "none" | "false" | "-" => false,
                other => {
                    return Err(format!(
                        "Invalid preflight desktop mode '{other}'; expected 'desktop' or 'no-desktop'"
                    )
                    .into());
                }
            };
            let advisories_flag = match *advisories {
                "advisories" => true,
                "no-advisories" | "none" | "false" | "-" => false,
                other => {
                    return Err(format!(
                        "Invalid preflight advisories mode '{other}'; expected 'advisories' or 'no-advisories'"
                    )
                    .into());
                }
            };
            let r = spectracraft_mono::preflight::check(
                Path::new(root),
                platform,
                desktop_flag,
                advisories_flag,
            )?;
            print_json(&r)?;
            if r["passed"] != true {
                return Err("Requested preflight gates did not pass".into());
            }
            Ok(())
        },
        ["six-note", out] => fixture(Path::new(out)),
        ["audit-migration", retired, active] => {
            print_json(&spectracraft_mono::migration::audit(Path::new(retired), Path::new(active))?)
        }
        ["compare-pcm", left, right] => {
            let (a, x) = qa::read_audio(Path::new(left))?;
            let (b, y) = qa::read_audio(Path::new(right))?;
            if a != b || x != y { return Err("WAV spec or decoded PCM differs".into()); }
            println!("Identical WAV spec and decoded PCM: {} samples", x.len());
            Ok(())
        }
        ["source-inventory",root] => print_json(&spectracraft_mono::migration::source_inventory(Path::new(root))?),
        ["verify-source",root,manifest] => {let expected:serde_json::Value=serde_json::from_reader(std::fs::File::open(manifest)?)?;let actual=spectracraft_mono::migration::source_inventory(Path::new(root))?;if actual!=expected{return Err("Source bundle fingerprints differ".into());}println!("All source fingerprints match");Ok(())},
        ["hash", input] => {
            let hash = spectracraft_mono::digest::sha256(&std::fs::read(input)?);
            println!("{hash}  {input}");
            Ok(())
        }
        ["stereo", input] => {
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 2 { return Err("Expected stereo WAV".into()); }
            print_json(&qa::stereo(&samples)?)
        }
        ["studio-catalogs"] => studio_catalogs(),
        ["studio-analysis", cfg] => studio_analysis(Path::new(cfg)),
        ["studio-capture", input, cfg, out] => {
            studio_capture(Path::new(input), Path::new(cfg), Path::new(out))
        }
        ["studio-prompt-render", cues, cfg, out] => {
            studio_prompt_render(Path::new(cues), Path::new(cfg), Path::new(out))
        }
        ["render-dry-source", cues, source_idx, out] => {
            render_dry_source(Path::new(cues), source_idx.parse()?, Path::new(out), None)
        }
        ["render-dry-source", cues, source_idx, out, voicing_cfg] => render_dry_source(
            Path::new(cues),
            source_idx.parse()?,
            Path::new(out),
            Some(Path::new(voicing_cfg)),
        ),
        ["inspect-cues", cues] => print_json(&qa::inspect_cues_file(Path::new(cues))?),
        ["render-patched-cues", in_cues, patches, out_cues, out_dry, source_idx, voicing_cfg] => {
            let src_opt = if *source_idx == "-" {
                None
            } else {
                Some(source_idx.parse()?)
            };
            let voicing_opt = if *voicing_cfg == "-" {
                None
            } else {
                Some(Path::new(voicing_cfg))
            };
            print_json(&qa::render_patched_cues_wav(
                Path::new(in_cues),
                Path::new(patches),
                Path::new(out_cues),
                Path::new(out_dry),
                src_opt,
                voicing_opt,
            )?)
        }
        ["dry-region-edit", cues, dry, cfg, out_edited, out_before, out_after] => dry_region_edit(
            Path::new(cues),
            Path::new(dry),
            Path::new(cfg),
            Path::new(out_edited),
            Path::new(out_before),
            Path::new(out_after),
        ),
        ["pipeline-render", dry, cfg, out] => {
            pipeline_render(Path::new(dry), Path::new(cfg), Path::new(out))
        }
        ["technical-report", before_wav, after_wav, out_json] => technical_report_cmd(
            Path::new(before_wav),
            Path::new(after_wav),
            Path::new(out_json),
            "SpectraCraft Session",
            "5-Stage Pipeline",
        ),
        ["technical-report", before_wav, after_wav, out_json, title, pipeline_label] => {
            technical_report_cmd(
                Path::new(before_wav),
                Path::new(after_wav),
                Path::new(out_json),
                title,
                pipeline_label,
            )
        }
        ["export-report", report_json, out_path, format] => {
            export_report_cmd(Path::new(report_json), Path::new(out_path), format)
        }
        ["export-daw", target, dry_wav, final_wav, out_dir] => export_daw_cmd(
            target,
            Path::new(dry_wav),
            Path::new(final_wav),
            Path::new(out_dir),
            None,
            "SpectraCraft Session",
            "24",
            None,
        ),
        ["export-daw", target, dry_wav, final_wav, out_dir, cues_json, title, bit_depth] => {
            let cues_opt = if *cues_json == "-" {
                None
            } else {
                Some(Path::new(cues_json))
            };
            export_daw_cmd(
                target,
                Path::new(dry_wav),
                Path::new(final_wav),
                Path::new(out_dir),
                cues_opt,
                title,
                bit_depth,
                None,
            )
        }
        ["export-daw", target, dry_wav, final_wav, out_dir, cues_json, title, bit_depth, engine_state_json] => {
            let cues_opt = if *cues_json == "-" {
                None
            } else {
                Some(Path::new(cues_json))
            };
            let state_opt = if *engine_state_json == "-" {
                None
            } else {
                Some(Path::new(engine_state_json))
            };
            export_daw_cmd(
                target,
                Path::new(dry_wav),
                Path::new(final_wav),
                Path::new(out_dir),
                cues_opt,
                title,
                bit_depth,
                state_opt,
            )
        }
        ["check-craft-libs"] => {
            print_json(&spectracraft_mono::report_export::check_craft_libs_status(false))
        }
        ["check-craft-libs", "--online"] => {
            print_json(&spectracraft_mono::report_export::check_craft_libs_status(true))
        }
        ["settings-get"] => {
            print_json(&spectracraft_mono::settings_store::load_settings(None))
        }
        ["settings-set", json_path] => {
            let next: spectracraft_mono::settings_store::SpectraCraftSettings =
                serde_json::from_reader(std::fs::File::open(Path::new(json_path))?)?;
            print_json(&spectracraft_mono::settings_store::save_settings(None, next)?)
        }
        ["settings-reset"] => {
            print_json(&spectracraft_mono::settings_store::reset_settings(None)?)
        }
        ["update-check", root] => {
            print_json(&spectracraft_mono::update_manager::run_update_check(
                Path::new(root),
                None,
                false,
            ))
        }
        ["update-check", root, "--online"] => {
            print_json(&spectracraft_mono::update_manager::run_update_check(
                Path::new(root),
                None,
                true,
            ))
        }
        ["update-action", root, "not_now", notice_id] => {
            let _ = root;
            let nid = if *notice_id == "-" { "" } else { *notice_id };
            print_json(&spectracraft_mono::update_manager::apply_not_now(
                None, nid,
            )?)
        }
        ["update-action", root, "download_later", target] => {
            let tgt = if *target == "-" { None } else { Some(*target) };
            print_json(&spectracraft_mono::update_manager::apply_download_later(
                Path::new(root),
                None,
                tgt,
            )?)
        }
        ["update-action", root, "update_now", target] => {
            let tgt = if *target == "-" { None } else { Some(*target) };
            print_json(&spectracraft_mono::update_manager::apply_update_now(
                Path::new(root),
                None,
                tgt,
            )?)
        }
        ["reference-shape", input, cues] => {
            reference_shape(Path::new(input), Path::new(cues), None)
        }
        ["reference-shape", input, cues, source_idx] => {
            reference_shape(Path::new(input), Path::new(cues), Some(source_idx.parse()?))
        }
        ["qualify-sources", manifest, criteria, out_dir] => {
            let report = spectracraft_mono::source_qualification::run_qualification_campaign(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                None,
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification did not pass all required automated cases (pass={}, fail={}, blocked={}, not_run={})",
                    report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["qualify-sources", manifest, criteria, out_dir, "--pitch-placement", mode_str] => {
            let mode = parse_pitch_placement_mode(mode_str)?;
            let report = spectracraft_mono::source_qualification::run_qualification_campaign_with_options(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                None,
                spectracraft_mono::source_qualification::ScorerVersion::V2_1PitchCoverage,
                mode,
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification (--pitch-placement {}) did not pass all required automated cases (pass={}, fail={}, blocked={}, not_run={})",
                    mode.as_str(), report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["qualify-sources", manifest, criteria, out_dir, "--case", case_id] => {
            let report = spectracraft_mono::source_qualification::run_qualification_campaign(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                Some(case_id),
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification case '{case_id}' did not pass (pass={}, fail={}, blocked={}, not_run={})",
                    report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["qualify-sources", manifest, criteria, out_dir, "--case", case_id, "--pitch-placement", mode_str] => {
            let mode = parse_pitch_placement_mode(mode_str)?;
            let report = spectracraft_mono::source_qualification::run_qualification_campaign_with_options(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                Some(case_id),
                spectracraft_mono::source_qualification::ScorerVersion::V2_1PitchCoverage,
                mode,
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification case '{case_id}' (--pitch-placement {}) did not pass (pass={}, fail={}, blocked={}, not_run={})",
                    mode.as_str(), report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["generate-coverage-matrix", manifest, out_matrix] => {
            print_json(&spectracraft_mono::source_qualification::generate_coverage_matrix_file(
                Path::new(manifest),
                Path::new(out_matrix),
            )?)
        }
        ["compare-scorer-baselines", manifest, criteria, out_json] => print_json(
            &spectracraft_mono::source_qualification::run_identical_scorer_baseline_attribution(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_json),
            )?,
        ),
        ["compare-historical-dirs", manifest, criteria, rest @ ..] if rest.len() >= 2 => {
            let out_json = rest[rest.len() - 1];
            let mut labeled_dirs = Vec::with_capacity(rest.len() - 1);
            let mut seen_labels = HashSet::new();
            for spec in &rest[..rest.len() - 1] {
                let Some((label, dir_str)) = spec.split_once('=') else {
                    return Err(format!(
                        "Invalid historical revision spec '{spec}'; expected LABEL=CASES_DIR"
                    )
                    .into());
                };
                if label.trim().is_empty() || dir_str.trim().is_empty() {
                    return Err(format!(
                        "Invalid historical revision spec '{spec}'; LABEL and CASES_DIR must be non-empty"
                    )
                    .into());
                }
                if !seen_labels.insert(label.to_string()) {
                    return Err(format!(
                        "Duplicate historical revision label '{label}'"
                    )
                    .into());
                }
                labeled_dirs.push((label.to_string(), std::path::PathBuf::from(dir_str)));
            }
            print_json(
                &spectracraft_mono::source_qualification::evaluate_verified_historical_artifact_dirs(
                    Path::new(manifest),
                    Path::new(criteria),
                    &labeled_dirs,
                    Path::new(out_json),
                )?,
            )
        }
        ["package-qualification-evidence", manifest, criteria, out_dir] => print_json(
            &spectracraft_mono::source_qualification::package_qualification_evidence(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
            )?,
        ),
        ["package-qualification-evidence", manifest, criteria, out_dir, "--pitch-placement", mode_str] => {
            let mode = parse_pitch_placement_mode(mode_str)?;
            print_json(
                &spectracraft_mono::source_qualification::package_qualification_evidence_with_placement(
                    Path::new(manifest),
                    Path::new(criteria),
                    Path::new(out_dir),
                    mode,
                )?,
            )
        }
        ["measure", input] => {
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            let sha = spectracraft_mono::app_session::sha256_f32_slice(&samples);
            let report = spectracraft_mono::metrics::compute_artifact_measurement(
                0,
                sha,
                &samples,
                spec.channels,
                spec.sample_rate,
            )?;
            print_json(&report)
        }
        ["spectrogram", input, out] => {
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 1 {
                return Err("Expected mono WAV; channel folding must be explicit".into());
            }
            qa::write_new(Path::new(out), qa::spectrogram_svg(&samples, spec.sample_rate)?.as_bytes())
        }
        ["repeat-baseline", rest @ ..] => {
            let mut slot: Option<String> = None;
            let mut manifest_path = std::path::PathBuf::from(
                spectracraft_mono::baseline_repeatability::DEFAULT_MANIFEST_PATH,
            );
            let mut corpus_dir: Option<std::path::PathBuf> = None;
            let mut json_out: Option<std::path::PathBuf> = None;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--slot" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --slot".into());
                        };
                        slot = Some((*v).to_string());
                        i += 2;
                    }
                    "--manifest" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --manifest".into());
                        };
                        manifest_path = std::path::PathBuf::from(*v);
                        i += 2;
                    }
                    "--corpus-dir" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --corpus-dir".into());
                        };
                        corpus_dir = Some(std::path::PathBuf::from(*v));
                        i += 2;
                    }
                    "--json-out" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --json-out".into());
                        };
                        json_out = Some(std::path::PathBuf::from(*v));
                        i += 2;
                    }
                    other => {
                        return Err(format!(
                            "Unknown repeat-baseline flag '{other}'; expected --slot <SLOT|all> [--manifest PATH] [--corpus-dir DIR] [--json-out PATH]"
                        )
                        .into());
                    }
                }
            }
            let Some(slot_id) = slot else {
                return Err(
                    "repeat-baseline requires --slot <SLOT|all>".into(),
                );
            };
            let report = spectracraft_mono::baseline_repeatability::run_repeat_baseline(
                &manifest_path,
                &slot_id,
                corpus_dir.as_deref(),
            )?;
            if let Some(out_path) = json_out {
                let bytes = serde_json::to_vec_pretty(&report)?;
                qa::write_new(&out_path, &bytes)?;
            }
            print_json(&report)?;
            if report.overall_status == "FAIL" {
                return Err(format!(
                    "Baseline repeatability FAILED for slot '{slot_id}' (passed={}/{}, failed={})",
                    report.verified_slots_passed,
                    report.verified_slots_checked,
                    report.verified_slots_failed
                )
                .into());
            }
            Ok(())
        }
        ["measured-harmonics", "analyze-render", input, out_cues, out_wav, rest @ ..] => {
            let mut start_s: Option<f64> = None;
            let mut end_s: Option<f64> = None;
            let mut f0_hz: Option<f64> = None;
            let mut cfg = spectracraft_mono::measured_harmonics::DynamicAnalysisConfig::default();
            let mut enable_texture = true;
            let mut force_static = false;
            let mut compact_json = false;
            let mut gain_scale = 1.0_f64;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--start" => {
                        start_s = Some(rest.get(i + 1).ok_or("Missing --start value")?.parse()?);
                        i += 2;
                    }
                    "--end" => {
                        end_s = Some(rest.get(i + 1).ok_or("Missing --end value")?.parse()?);
                        i += 2;
                    }
                    "--f0" => {
                        f0_hz = Some(rest.get(i + 1).ok_or("Missing --f0 value")?.parse()?);
                        i += 2;
                    }
                    "--hop-s" => {
                        cfg.hop_s = rest.get(i + 1).ok_or("Missing --hop-s value")?.parse()?;
                        i += 2;
                    }
                    "--inharmonicity" => {
                        let raw = rest.get(i + 1).ok_or("Missing --inharmonicity value")?;
                        cfg.inharmonicity_b = raw.parse()?;
                        i += 2;
                    }
                    "--noise-bands" => {
                        let raw = rest.get(i + 1).ok_or("Missing --noise-bands value")?;
                        cfg.noise_bands = raw.parse()?;
                        i += 2;
                    }
                    "--max-harmonics" => {
                        let raw = rest.get(i + 1).ok_or("Missing --max-harmonics value")?;
                        cfg.max_harmonics = raw.parse()?;
                        i += 2;
                    }
                    "--auto-inharmonicity" => {
                        cfg.auto_inharmonicity = true;
                        i += 1;
                    }
                    "--gate-quiet-noise" => {
                        cfg.gate_quiet_noise = true;
                        i += 1;
                    }
                    "--compact" => {
                        compact_json = true;
                        i += 1;
                    }
                    "--seed" => {
                        cfg.seed = rest.get(i + 1).ok_or("Missing --seed value")?.parse()?;
                        i += 2;
                    }
                    "--gain-scale" => {
                        gain_scale = rest.get(i + 1).ok_or("Missing --gain-scale value")?.parse()?;
                        i += 2;
                    }
                    "--no-texture" => {
                        enable_texture = false;
                        i += 1;
                    }
                    "--static-harmonics" => {
                        force_static = true;
                        i += 1;
                    }
                    "--adaptive-window" => {
                        cfg.adaptive_window = true;
                        i += 1;
                    }
                    "--follow-pitch" => {
                        cfg.follow_pitch = true;
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown measured-harmonics flag '{other}'").into());
                    }
                }
            }
            if !gain_scale.is_finite() || gain_scale < 0.0 {
                return Err(format!(
                    "Invalid --gain-scale value '{gain_scale}'; must be finite and >= 0"
                )
                .into());
            }
            if !cfg.hop_s.is_finite() || cfg.hop_s <= 0.0 {
                return Err(format!(
                    "Invalid --hop-s value '{}'; must be finite and > 0",
                    cfg.hop_s
                )
                .into());
            }
            if !cfg.inharmonicity_b.is_finite() || cfg.inharmonicity_b < 0.0 {
                return Err(format!(
                    "Invalid --inharmonicity value '{}'; must be finite and >= 0",
                    cfg.inharmonicity_b
                )
                .into());
            }
            if cfg.noise_bands != 4 && !(8..=32).contains(&cfg.noise_bands) {
                return Err(format!(
                    "noise_bands must be 4 or in 8..=32, got {}",
                    cfg.noise_bands
                )
                .into());
            }
            if cfg.max_harmonics == 0 || cfg.max_harmonics > 64 {
                return Err(format!(
                    "max_harmonics must be in 1..=64, got {}",
                    cfg.max_harmonics
                )
                .into());
            }
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 1 {
                return Err("Expected mono WAV for measured-harmonics".into());
            }
            let dur_s = samples.len() as f64 / f64::from(spec.sample_rate);
            let s0 = start_s.unwrap_or(0.0);
            let s1 = end_s.unwrap_or(dur_s);
            let f0 = f0_hz.ok_or("measured-harmonics analyze-render requires --f0 HZ")?;

            let t0 = std::time::Instant::now();
            let profile = spectracraft_mono::measured_harmonics::analyze_dynamic_performance_cues(
                &samples,
                spec.sample_rate,
                f0,
                s0,
                s1,
                &cfg,
            )?;
            let analysis_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let cues_bytes = if compact_json {
                serde_json::to_vec(&profile)?
            } else {
                serde_json::to_vec_pretty(&profile)?
            };
            qa::write_new(Path::new(out_cues), &cues_bytes)?;

            let t1 = std::time::Instant::now();
            let rendered = spectracraft_mono::measured_harmonics::render_dynamic_performance(
                &profile,
                samples.len(),
                enable_texture,
                force_static,
                gain_scale,
            )?;
            let synthesis_ms = t1.elapsed().as_secs_f64() * 1000.0;
            spectracraft_mono::write_wav(spec.sample_rate, &rendered, Path::new(out_wav))?;
            let out_sha = spectracraft_mono::app_session::sha256_f32_slice(&rendered);

            print_json(&serde_json::json!({
                "status": "OK",
                "sample_rate": spec.sample_rate,
                "duration_s": dur_s,
                "frames": profile.frames.len(),
                "analysis_window_samples": profile.analysis_window_samples,
                "window_periods_used": profile.window_periods_used,
                "inharmonicity_b": profile.inharmonicity_b,
                "noise_bands": cfg.noise_bands,
                "max_harmonics": profile.max_harmonics,
                "excitation_regime": profile.excitation_regime,
                "interior_drop_db": profile.interior_drop_db,
                "analysis_ms": analysis_ms,
                "synthesis_ms": synthesis_ms,
                "rtf_total": (analysis_ms + synthesis_ms) / 1000.0 / dur_s.max(1e-6),
                "cues_json_bytes": cues_bytes.len(),
                "output_sha256": out_sha,
            }))
        }
        ["measured-harmonics", "auto-reconstruct", input, out_cues, out_wav, rest @ ..] => {
            let mut cfg = spectracraft_mono::measured_harmonics::DynamicAnalysisConfig {
                adaptive_window: true,
                follow_pitch: true,
                noise_bands: 16,
                auto_inharmonicity: true,
                gate_quiet_noise: true,
                max_harmonics: 32,
                ..Default::default()
            };
            let mut enable_texture = true;
            let mut compact_json = true;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--hop-s" => {
                        cfg.hop_s = rest.get(i + 1).ok_or("Missing --hop-s value")?.parse()?;
                        i += 2;
                    }
                    "--noise-bands" => {
                        let raw = rest.get(i + 1).ok_or("Missing --noise-bands value")?;
                        cfg.noise_bands = raw.parse()?;
                        i += 2;
                    }
                    "--max-harmonics" => {
                        let raw = rest.get(i + 1).ok_or("Missing --max-harmonics value")?;
                        cfg.max_harmonics = raw.parse()?;
                        i += 2;
                    }
                    "--no-auto-inharmonicity" => {
                        cfg.auto_inharmonicity = false;
                        i += 1;
                    }
                    "--no-gate-quiet-noise" => {
                        cfg.gate_quiet_noise = false;
                        i += 1;
                    }
                    "--no-texture" => {
                        enable_texture = false;
                        i += 1;
                    }
                    "--pretty" => {
                        compact_json = false;
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown auto-reconstruct flag '{other}'").into());
                    }
                }
            }
            if !cfg.hop_s.is_finite() || cfg.hop_s <= 0.0 {
                return Err(format!(
                    "Invalid --hop-s value '{}'; must be finite and > 0",
                    cfg.hop_s
                )
                .into());
            }
            if cfg.noise_bands != 4 && !(8..=32).contains(&cfg.noise_bands) {
                return Err(format!(
                    "noise_bands must be 4 or in 8..=32, got {}",
                    cfg.noise_bands
                )
                .into());
            }
            if cfg.max_harmonics == 0 || cfg.max_harmonics > 64 {
                return Err(format!(
                    "max_harmonics must be in 1..=64, got {}",
                    cfg.max_harmonics
                )
                .into());
            }
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 1 {
                return Err("Expected mono WAV for auto-reconstruct".into());
            }
            let dur_s = samples.len() as f64 / f64::from(spec.sample_rate);
            let t0 = std::time::Instant::now();
            let discovered = spectracraft_mono::measured_harmonics::detect_autonomous_events(
                &samples,
                spec.sample_rate,
            );
            let mut events = Vec::new();
            for (s0, s1, f0_est) in &discovered {
                let prof = spectracraft_mono::measured_harmonics::analyze_dynamic_performance_cues(
                    &samples,
                    spec.sample_rate,
                    *f0_est,
                    *s0,
                    *s1,
                    &cfg,
                )?;
                events.push(prof);
            }
            let analysis_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let bundle = spectracraft_mono::measured_harmonics::DynamicPerformanceBundle {
                schema_version: 1,
                source_free: true,
                sample_rate: spec.sample_rate,
                total_samples: samples.len(),
                discovery_mode: "blind_autonomous_rms_autocorr".into(),
                events,
            };
            let cues_bytes = if compact_json {
                serde_json::to_vec(&bundle)?
            } else {
                serde_json::to_vec_pretty(&bundle)?
            };
            qa::write_new(Path::new(out_cues), &cues_bytes)?;
            let t1 = std::time::Instant::now();
            let rendered = spectracraft_mono::measured_harmonics::render_blind_bundle(
                &bundle,
                enable_texture,
            )?;
            let synthesis_ms = t1.elapsed().as_secs_f64() * 1000.0;
            spectracraft_mono::write_wav(spec.sample_rate, &rendered, Path::new(out_wav))?;
            let summaries: Vec<_> = bundle
                .events
                .iter()
                .map(|ev| {
                    serde_json::json!({
                        "start_s": ev.start_s,
                        "end_s": ev.end_s,
                        "frames": ev.frames.len(),
                        "inharmonicity_b": ev.inharmonicity_b,
                        "excitation_regime": ev.excitation_regime,
                        "interior_drop_db": ev.interior_drop_db,
                        "initial_f0_hz": ev.frames.first().map(|f| f.f0_hz).unwrap_or(0.0),
                    })
                })
                .collect();
            print_json(&serde_json::json!({
                "status": "OK",
                "sample_rate": spec.sample_rate,
                "duration_s": dur_s,
                "discovery_mode": bundle.discovery_mode,
                "events_count": bundle.events.len(),
                "events": summaries,
                "analysis_ms": analysis_ms,
                "synthesis_ms": synthesis_ms,
                "rtf_total": (analysis_ms + synthesis_ms) / 1000.0 / dur_s.max(1e-6),
                "cues_json_bytes": cues_bytes.len(),
                "output_sha256": spectracraft_mono::app_session::sha256_f32_slice(&rendered),
            }))
        }
        ["measured-harmonics", "render-cues", cues_path, out_wav, rest @ ..] => {
            let mut n_samples: Option<usize> = None;
            let mut enable_texture = true;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--samples" => {
                        n_samples = Some(rest.get(i + 1).ok_or("Missing --samples value")?.parse()?);
                        i += 2;
                    }
                    "--no-texture" => {
                        enable_texture = false;
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown render-cues flag '{other}'").into());
                    }
                }
            }
            let bytes = read_bounded_json_bytes(Path::new(cues_path))?;
            let profile: spectracraft_mono::measured_harmonics::DynamicHarmonicProfile =
                serde_json::from_slice(&bytes)?;
            profile.validate()?;
            let max_samples = (profile.sample_rate as usize).saturating_mul(3600);
            let n = match n_samples {
                Some(explicit) => explicit,
                None => {
                    let est = (profile.end_s * f64::from(profile.sample_rate)).ceil();
                    if !est.is_finite() || est < 0.0 || est > max_samples as f64 {
                        return Err("Cue profile duration exceeds 1-hour render limit".into());
                    }
                    est as usize
                }
            };
            if n > max_samples {
                return Err(format!(
                    "Requested render length ({n} samples) exceeds 1-hour cap ({max_samples})"
                )
                .into());
            }
            let rendered = spectracraft_mono::measured_harmonics::render_dynamic_performance(
                &profile,
                n,
                enable_texture,
                false,
                1.0,
            )?;
            spectracraft_mono::pipeline::write_wav_f32_atomic(
                Path::new(out_wav),
                profile.sample_rate,
                &rendered,
            )?;
            print_json(&serde_json::json!({
                "status": "OK",
                "samples": rendered.len(),
                "output_sha256": spectracraft_mono::app_session::sha256_f32_slice(&rendered),
            }))
        }
        ["measured-harmonics", "render-bundle", bundle_path, out_wav, rest @ ..] => {
            let mut enable_texture = true;
            for flag in rest {
                match *flag {
                    "--no-texture" => enable_texture = false,
                    other => {
                        return Err(format!("Unknown render-bundle flag '{other}'").into());
                    }
                }
            }
            let bytes = read_bounded_json_bytes(Path::new(bundle_path))?;
            let bundle: spectracraft_mono::measured_harmonics::DynamicPerformanceBundle =
                serde_json::from_slice(&bytes)?;
            bundle.validate()?;
            let rendered = spectracraft_mono::measured_harmonics::render_blind_bundle(
                &bundle,
                enable_texture,
            )?;
            spectracraft_mono::pipeline::write_wav_f32_atomic(
                Path::new(out_wav),
                bundle.sample_rate,
                &rendered,
            )?;
            print_json(&serde_json::json!({
                "status": "OK",
                "schema_version": bundle.schema_version,
                "sample_rate": bundle.sample_rate,
                "samples": rendered.len(),
                "events_count": bundle.events.len(),
                "enable_texture": enable_texture,
                "output_sha256": spectracraft_mono::app_session::sha256_f32_slice(&rendered),
            }))
        }
        ["audit-vector-layer", rest @ ..] => {
            let mut input_wav: Option<&str> = None;
            let mut f0_override: Option<f64> = None;
            let mut json_out: Option<&str> = None;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--input" => {
                        input_wav = Some(rest.get(i + 1).ok_or("Missing --input WAV path")?);
                        i += 2;
                    }
                    "--f0" => {
                        f0_override = Some(rest.get(i + 1).ok_or("Missing --f0 Hz value")?.parse()?);
                        i += 2;
                    }
                    "--json-out" => {
                        json_out = Some(rest.get(i + 1).ok_or("Missing --json-out path")?);
                        i += 2;
                    }
                    other => {
                        return Err(format!("Unknown audit-vector-layer flag '{other}'").into());
                    }
                }
            }
            if let Some(wav_path) = input_wav {
                let (spec, samples) = qa::read_audio(Path::new(wav_path))?;
                if spec.channels != 1 {
                    return Err("Expected mono WAV for audit-vector-layer --input".into());
                }
                let sha = spectracraft_mono::app_session::sha256_f32_slice(&samples);
                let snap = spectracraft_mono::vector_audit::audit_mono_f32_buffer(
                    &sha,
                    &samples,
                    spec.sample_rate,
                    f0_override,
                    spectracraft_mono::vector_audit::VectorLayerMixControls::default(),
                )
                .ok_or("Audio buffer too short or invalid sample rate for 7-Gate vector audit")?;
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&snap)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&snap)?;
                if !snap.gates.all_gates_passed {
                    return Err("7-Gate perceptual vector-layer audit FAILED on input WAV".into());
                }
                Ok(())
            } else {
                let report = spectracraft_mono::vector_audit::run_vector_layer_self_audit_suite();
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&report)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&report)?;
                if report.get("passed").and_then(serde_json::Value::as_bool) != Some(true) {
                    return Err("7-Gate perceptual vector-layer self-audit suite FAILED".into());
                }
                Ok(())
            }
        }
        ["audit-hdr-solid", rest @ ..] => {
            let mut input_wav: Option<&str> = None;
            let mut prior_id: Option<&str> = None;
            let mut cutoff_hz: f64 = 0.0;
            let mut dropout_window_s: Option<[f64; 2]> = None;
            let mut force_study12 = false;
            let mut out_wav: Option<&str> = None;
            let mut out_trash_wav: Option<&str> = None;
            let mut json_out: Option<&str> = None;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--input" => {
                        input_wav = Some(rest.get(i + 1).ok_or("Missing --input WAV path")?);
                        i += 2;
                    }
                    "--prior" => {
                        prior_id = Some(rest.get(i + 1).ok_or("Missing --prior CATALOG_204 ID")?);
                        i += 2;
                    }
                    "--cutoff-hz" => {
                        let parsed: f64 = rest
                            .get(i + 1)
                            .ok_or("Missing --cutoff-hz value")?
                            .parse()?;
                        if !parsed.is_finite() || parsed < 0.0 {
                            return Err(format!(
                                "Invalid --cutoff-hz value '{parsed}'; must be finite and >= 0"
                            )
                            .into());
                        }
                        cutoff_hz = parsed;
                        i += 2;
                    }
                    "--dropout" => {
                        let raw_span = rest
                            .get(i + 1)
                            .ok_or("Missing --dropout START_S:END_S span")?;
                        let (a_str, b_str) = raw_span
                            .split_once(':')
                            .ok_or("Expected --dropout START_S:END_S")?;
                        let a: f64 = a_str.parse()?;
                        let b: f64 = b_str.parse()?;
                        if !a.is_finite() || !b.is_finite() || b <= a || a < 0.0 {
                            return Err("Invalid --dropout span (expected 0 <= START_S < END_S)"
                                .into());
                        }
                        dropout_window_s = Some([a, b]);
                        i += 2;
                    }
                    "--study12-suite" => {
                        force_study12 = true;
                        i += 1;
                    }
                    "--out-wav" => {
                        out_wav = Some(rest.get(i + 1).ok_or("Missing --out-wav path")?);
                        i += 2;
                    }
                    "--out-trash-wav" => {
                        out_trash_wav =
                            Some(rest.get(i + 1).ok_or("Missing --out-trash-wav path")?);
                        i += 2;
                    }
                    "--json-out" => {
                        json_out = Some(rest.get(i + 1).ok_or("Missing --json-out path")?);
                        i += 2;
                    }
                    other if !other.starts_with('-') && input_wav.is_none() => {
                        input_wav = Some(other);
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown audit-hdr-solid flag '{other}'").into());
                    }
                }
            }
            if let Some(wav_path) = input_wav.filter(|_| !force_study12) {
                let (spec, samples) = qa::read_audio(Path::new(wav_path))?;
                if spec.channels != 1 {
                    return Err("Expected 1-channel mono WAV for audit-hdr-solid --input".into());
                }
                let sha = spectracraft_mono::app_session::sha256_f32_slice(&samples);
                let controls = spectracraft_mono::book_priors::HdrSolidGradingControls {
                    damaged_cutoff_hz: if cutoff_hz.is_finite() && cutoff_hz > 0.0 {
                        cutoff_hz
                    } else {
                        0.0
                    },
                    dropout_window_s,
                    ..spectracraft_mono::book_priors::HdrSolidGradingControls::default()
                };
                let (solid, trash, report) =
                    spectracraft_mono::vector_audit::audit_hdr_solid_buffer_with_outputs(
                        &sha,
                        &samples,
                        spec.sample_rate,
                        prior_id,
                        controls,
                    )
                    .ok_or("Audio buffer too short or unsupported sample rate for HDR solid audit")?;
                if let Some(dst_wav) = out_wav {
                    spectracraft_mono::pipeline::write_wav_f32_atomic(
                        Path::new(dst_wav),
                        spec.sample_rate,
                        &solid,
                    )?;
                }
                if let Some(dst_trash) = out_trash_wav {
                    spectracraft_mono::pipeline::write_wav_f32_atomic(
                        Path::new(dst_trash),
                        spec.sample_rate,
                        &trash,
                    )?;
                }
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&report)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&report)?;
                if !report.all_gates_passed {
                    return Err("Laws 25-28 HDR solidification buffer audit FAILED".into());
                }
                Ok(())
            } else {
                let suite = spectracraft_mono::vector_audit::run_study12_hdr_solid_suite();
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&suite)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&suite)?;
                if !suite.passed {
                    return Err("Study 12 (Laws 25-28) synthetic proof suite FAILED".into());
                }
                Ok(())
            }
        }
        ["verify-blind-bundle-replay", rest @ ..] => {
            let mut json_out: Option<&str> = None;
            let mut keep_temp = false;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--json-out" => {
                        json_out = Some(rest.get(i + 1).ok_or("Missing --json-out path")?);
                        i += 2;
                    }
                    "--keep-temp" => {
                        keep_temp = true;
                        i += 1;
                    }
                    other => {
                        return Err(
                            format!("Unknown verify-blind-bundle-replay flag '{other}'").into()
                        );
                    }
                }
            }
            verify_blind_bundle_replay_cmd(json_out.map(Path::new), keep_temp)
        }
        _ => Err(concat!(
            "Usage: spectracraft-qa stereo INPUT | engineering INPUT | measure INPUT | spectrogram INPUT OUTPUT.svg | ",
            "repeat-baseline --slot <SLOT|all> [--manifest PATH] [--corpus-dir DIR] [--json-out PATH] | ",
            "audit-vector-layer [--input WAV] [--f0 HZ] [--json-out PATH] | ",
            "audit-hdr-solid [--input WAV] [--prior ID] [--cutoff-hz HZ] [--dropout A:B] [--study12-suite] [--out-wav PATH] [--out-trash-wav PATH] [--json-out PATH] | ",
            "verify-blind-bundle-replay [--json-out PATH] [--keep-temp] | ",
            "measured-harmonics analyze-render INPUT.wav OUT_CUES.json OUT_RENDER.wav --f0 HZ [--start S] [--end S] [--hop-s H] [--inharmonicity B] [--auto-inharmonicity] [--noise-bands N] [--max-harmonics K] [--gate-quiet-noise] [--compact] [--seed U64] [--gain-scale G] [--no-texture] [--static-harmonics] [--adaptive-window] [--follow-pitch] | ",
            "measured-harmonics auto-reconstruct INPUT.wav OUT_CUES.json OUT_RENDER.wav [--hop-s H] [--noise-bands N] [--max-harmonics K] [--no-auto-inharmonicity] [--no-gate-quiet-noise] [--no-texture] [--pretty] | ",
            "measured-harmonics render-cues CUES.json OUT_RENDER.wav [--samples N] [--no-texture] | ",
            "measured-harmonics render-bundle BUNDLE.json OUT_RENDER.wav [--no-texture] | ",
            "qualify-sources MANIFEST.json CRITERIA.json OUT_DIR [--case ID] [--pitch-placement off|on] | ",
            "package-qualification-evidence MANIFEST.json CRITERIA.json OUT_DIR [--pitch-placement off|on] | ",
            "generate-coverage-matrix MANIFEST.json OUT_MATRIX.json | ",
            "six-note OUTPUT.wav | gap-grid INPUT | gap-corpus INPUT_DIR | compare-pcm LEFT RIGHT | ",
            "hash FILE | audit-migration RETIRED_DIR CRATE | source-inventory CRATE | verify-source CRATE MANIFEST | ",
            "preflight CRATE [PLATFORM core|desktop skip|advisories] | guitar-legacy|guitar-boundaries GUITAR_ROOT | ",
            "guitar-verify INPUT NEW_DIR | guitar-variants INPUT CUES.json NEW_DIR all|VARIANT[,...] | ",
            "guitar-pitch-check REF.wav CAND.wav START_S END_S | ",
            "flute-layers|flute-faint|flute-cutoffs|flute-trace INPUT | verify-flute REPORT | ",
            "gesture|faint-export|accent-figure INPUT OUTPUT | cutoff-export|cue-passes INPUT NEW_DIR | ",
            "smoke INPUT_DIR | smoke-export INPUT_DIR NEW_DIR | six-samples|round2|round3|independent|masked-holdout PACK_ROOT | ",
            "sampler-run PACK_ROOT NEW_DIR plain|guard|shape | verify-corpus ROUND3 INDEPENDENT SIX | ",
            "capture-experiments|reference-match INPUT NEW_DIR | capture-figures DIR | response-figure OUTPUT.svg | reference-figures INPUT DIR"
        ).into()),
    }
}

fn blind_replay_next_unit_f64(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
}

fn generate_two_note_string_fixture(rate: u32) -> Vec<f64> {
    let dur_s = 1.60_f64;
    let n = (f64::from(rate) * dur_s).round() as usize;
    let mut samples = vec![0.0_f64; n];
    let mut rng_state = 20_261_220_u64;

    let mut add_note =
        |t0: f64, t1: f64, f0: f64, partials: &[(usize, f64, f64)], noise_amp: f64| {
            let i0 = (t0 * f64::from(rate)).round() as usize;
            let i1 = n.min((t1 * f64::from(rate)).round() as usize);
            let mut phases: Vec<f64> = partials
                .iter()
                .map(|(k, _, _)| 0.25 * (*k as f64))
                .collect();
            for (offset, sample_slot) in samples[i0..i1].iter_mut().enumerate() {
                let i = i0 + offset;
                let dt = (offset as f64) / f64::from(rate);
                let rem = ((i1 - i) as f64) / f64::from(rate);
                let env = (dt / 0.015).min(1.0) * (rem / 0.045).min(1.0);
                let mut val = 0.0_f64;
                for (idx, &(k, amp, decay)) in partials.iter().enumerate() {
                    let kf = k as f64;
                    let fk = kf * f0 * (1.0 + 4.0e-5 * kf * kf).sqrt();
                    phases[idx] += 2.0 * std::f64::consts::PI * fk / f64::from(rate);
                    val += amp * (-decay * dt).exp() * phases[idx].sin();
                }
                if noise_amp > 0.0 {
                    let u = blind_replay_next_unit_f64(&mut rng_state);
                    val += noise_amp * (u * 2.0 - 1.0) * (-1.5 * dt).exp();
                }
                *sample_slot += 0.20 * env * val;
            }
        };

    // Note 1: A3 (220 Hz) [0.06..0.56s], Note 2: E4 (329.63 Hz) [0.96..1.50s], gap [0.56..0.96s]
    add_note(
        0.06,
        0.56,
        220.0,
        &[
            (1, 1.0, 0.4),
            (2, 0.65, 0.9),
            (3, 0.45, 1.6),
            (4, 0.30, 2.2),
            (5, 0.18, 2.8),
        ],
        0.04,
    );
    add_note(
        0.96,
        1.50,
        329.63,
        &[
            (1, 1.0, 0.35),
            (2, 0.55, 0.8),
            (3, 0.35, 1.4),
            (4, 0.22, 2.0),
            (5, 0.14, 2.6),
        ],
        0.03,
    );
    samples
}

fn write_mono_pcm16_from_f64(path: &Path, rate: u32, samples: &[f64]) -> Result<()> {
    let pcm: Vec<i16> = samples
        .iter()
        .map(|s| (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
        .collect();
    qa::write_wav_new_i16(rate, &pcm, path)
}

fn read_mono_wav_f32(path: &Path) -> Result<(u32, Vec<f32>)> {
    let (spec, samples) = qa::read_audio(path)?;
    if spec.channels != 1 {
        return Err(format!(
            "Expected mono WAV at {}, got {} channels",
            path.display(),
            spec.channels
        )
        .into());
    }
    Ok((spec.sample_rate, samples))
}

fn slice_rms_f64(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = xs.iter().map(|v| v * v).sum();
    (sum_sq / (xs.len() as f64)).sqrt()
}

fn simple_centroid_hz(xs: &[f64], rate: u32) -> f64 {
    let n_fft = 2048_usize;
    if xs.len() < n_fft {
        return 0.0;
    }
    let start = (xs.len() / 2).saturating_sub(n_fft / 2);
    let seg = &xs[start..start + n_fft];
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let rate_f = f64::from(rate);
    for b in 0..64_usize {
        let hz = 80.0 * (12_000.0_f64 / 80.0).powf((b as f64) / 63.0);
        if hz >= rate_f * 0.45 {
            break;
        }
        let step = 2.0 * std::f64::consts::PI * hz / rate_f;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (i, &v) in seg.iter().enumerate() {
            let w = 0.5
                * (1.0 - (2.0 * std::f64::consts::PI * (i as f64) / ((n_fft - 1) as f64)).cos());
            let ang = step * (i as f64);
            let (s, c) = ang.sin_cos();
            re += v * w * c;
            im -= v * w * s;
        }
        let mag = re.hypot(im);
        num += hz * mag;
        den += mag;
    }
    if den > 1.0e-12 {
        num / den
    } else {
        0.0
    }
}

fn round_places(val: f64, places: i32) -> f64 {
    let factor = 10.0_f64.powi(places);
    (val * factor).round() / factor
}

fn run_fresh_qa_subcommand(exe: &Path, args: &[&str]) -> Result<std::process::Output> {
    let out = std::process::Command::new(exe).args(args).output()?;
    Ok(out)
}

fn run_fresh_qa_checked(exe: &Path, args: &[&str]) -> Result<serde_json::Value> {
    let out = run_fresh_qa_subcommand(exe, args)?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "spectracraft-qa child command {:?} failed ({}): {}",
            args,
            out.status,
            stderr.trim()
        )
        .into());
    }
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    Ok(parsed)
}

fn verify_blind_bundle_replay_cmd(json_out: Option<&Path>, keep_temp: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let work =
        std::env::temp_dir().join(format!("sc-blind-replay-{}-{}", std::process::id(), nanos));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&work)?;
    }
    #[cfg(not(unix))]
    {
        std::fs::DirBuilder::new().create(&work)?;
    }

    let result = verify_blind_bundle_replay_inner(&exe, &work, json_out);
    if !keep_temp {
        let _ = std::fs::remove_dir_all(&work);
    }
    result
}

fn verify_blind_bundle_replay_inner(
    exe: &Path,
    work: &Path,
    json_out: Option<&Path>,
) -> Result<()> {
    let rate = 44_100_u32;
    let fixture = generate_two_note_string_fixture(rate);
    let input_wav = work.join("string_fixture.wav");
    write_mono_pcm16_from_f64(&input_wav, rate, &fixture)?;
    let dur_s = (fixture.len() as f64) / f64::from(rate);

    let input_wav_s = input_wav.to_str().ok_or("Non-UTF8 temp path")?;

    // 1. Fresh-process auto-reconstruct (first pass)
    let bundle_path = work.join("bundle.json");
    let first_wav = work.join("first.wav");
    let bundle_s = bundle_path.to_str().ok_or("Non-UTF8 bundle path")?;
    let first_s = first_wav.to_str().ok_or("Non-UTF8 first wav path")?;
    let t0 = std::time::Instant::now();
    let j1 = run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "auto-reconstruct",
            input_wav_s,
            bundle_s,
            first_s,
        ],
    )?;
    let auto_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Isolated fresh-process replay (directory contains ONLY bundle.json)
    let isolated = work.join("isolated");
    std::fs::create_dir_all(&isolated)?;
    let iso_bundle = isolated.join("bundle.json");
    std::fs::copy(&bundle_path, &iso_bundle)?;
    let mut entries = Vec::new();
    for ent in std::fs::read_dir(&isolated)? {
        let ent = ent?;
        entries.push(ent.file_name().to_string_lossy().into_owned());
    }
    if entries != ["bundle.json"] {
        return Err(
            format!("Isolated dir must contain only bundle.json, found {entries:?}").into(),
        );
    }
    let replay_wav = isolated.join("replay.wav");
    let iso_bundle_s = iso_bundle.to_str().ok_or("Non-UTF8 iso bundle path")?;
    let replay_s = replay_wav.to_str().ok_or("Non-UTF8 replay wav path")?;
    let t1 = std::time::Instant::now();
    let j_rep = run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "render-bundle",
            iso_bundle_s,
            replay_s,
        ],
    )?;
    let replay_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let (r_first, s_first) = read_mono_wav_f32(&first_wav)?;
    let (r_rep, s_rep) = read_mono_wav_f32(&replay_wav)?;
    if r_first != rate || r_rep != rate {
        return Err(format!(
            "Sample rate mismatch: first={r_first}, replay={r_rep}, expected={rate}"
        )
        .into());
    }
    if s_first.len() != fixture.len() || s_rep.len() != fixture.len() {
        return Err(
            "Sample length mismatch between auto-reconstruct, render-bundle, and fixture".into(),
        );
    }
    let bits_match = s_first
        .iter()
        .zip(s_rep.iter())
        .all(|(a, b)| a.to_bits() == b.to_bits());
    if !bits_match {
        return Err("Fresh-process render-bundle samples differ from auto-reconstruct!".into());
    }
    if j1.get("output_sha256") != j_rep.get("output_sha256") {
        return Err(
            "output_sha256 mismatch between auto-reconstruct and isolated render-bundle".into(),
        );
    }
    let first_file_sha = spectracraft_mono::digest::sha256(&std::fs::read(&first_wav)?);
    let replay_file_sha = spectracraft_mono::digest::sha256(&std::fs::read(&replay_wav)?);
    if first_file_sha != replay_file_sha {
        return Err("WAV file SHA-256 mismatch between auto-reconstruct and render-bundle".into());
    }

    // Silence gap check [0.62s .. 0.90s]
    let gap_lo = (0.62 * f64::from(rate)) as usize;
    let gap_hi = ((0.90 * f64::from(rate)) as usize).min(s_rep.len());
    let gap_max_abs = s_rep[gap_lo..gap_hi]
        .iter()
        .fold(0.0_f32, |acc, v| acc.max(v.abs()));
    if gap_max_abs != 0.0 {
        return Err(format!("Expected strictly silent gap, got max_abs={gap_max_abs}").into());
    }

    // 3. Determinism check (second full auto-reconstruct)
    let bundle2_path = work.join("bundle2.json");
    let second_wav = work.join("second.wav");
    let bundle2_s = bundle2_path.to_str().ok_or("Non-UTF8 bundle2 path")?;
    let second_s = second_wav.to_str().ok_or("Non-UTF8 second wav path")?;
    let j2 = run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "auto-reconstruct",
            input_wav_s,
            bundle2_s,
            second_s,
        ],
    )?;
    if j1.get("output_sha256") != j2.get("output_sha256") {
        return Err("auto-reconstruct is not deterministic across fresh processes!".into());
    }
    let bundle_bytes_vec = std::fs::read(&bundle_path)?;
    if bundle_bytes_vec != std::fs::read(&bundle2_path)? {
        return Err("bundle.json bytes differ across repeated auto-reconstruct runs!".into());
    }

    // 4. Empty bundle renders exact silence
    let empty_json = work.join("empty.json");
    let empty_wav = work.join("empty.wav");
    let empty_payload = serde_json::json!({
        "schema_version": 1,
        "source_free": true,
        "sample_rate": rate,
        "total_samples": 1024,
        "discovery_mode": "blind_autonomous_rms_autocorr",
        "events": [],
    });
    std::fs::write(&empty_json, serde_json::to_vec(&empty_payload)?)?;
    run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "render-bundle",
            empty_json.to_str().ok_or("Non-UTF8 empty json")?,
            empty_wav.to_str().ok_or("Non-UTF8 empty wav")?,
        ],
    )?;
    let (r_e, s_e) = read_mono_wav_f32(&empty_wav)?;
    if r_e != rate || s_e.len() != 1024 || s_e.iter().any(|&v| v != 0.0) {
        return Err("Empty bundle did not render 1,024 samples of exact 0.0 silence".into());
    }

    // 5. Negative bundle & unknown-flag rejections
    let valid_bundle: serde_json::Value = serde_json::from_slice(&bundle_bytes_vec)?;
    let mut mutated_specs: Vec<(&'static str, String)> = Vec::new();
    mutated_specs.push(("invalid_json", "{not valid json".to_string()));
    {
        let mut v = valid_bundle.clone();
        v["schema_version"] = serde_json::json!(99);
        mutated_specs.push(("bad_schema", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["source_free"] = serde_json::json!(false);
        mutated_specs.push(("source_free_false", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["sample_rate"] = serde_json::json!(0);
        mutated_specs.push(("sample_rate_zero", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["total_samples"] = serde_json::json!((rate as u64) * 3601);
        mutated_specs.push(("oversized_total_samples", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["discovery_mode"] = serde_json::json!("   ");
        mutated_specs.push(("empty_discovery_mode", serde_json::to_string(&v)?));
    }
    if valid_bundle
        .get("events")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|arr| !arr.is_empty())
    {
        let mut ev_mismatch = valid_bundle.clone();
        ev_mismatch["events"][0]["sample_rate"] = serde_json::json!(48_000);
        mutated_specs.push(("event_rate_mismatch", serde_json::to_string(&ev_mismatch)?));

        let mut ev_bad_ts = valid_bundle.clone();
        ev_bad_ts["events"][0]["frames"][0]["t_s"] = serde_json::json!(-1.0);
        mutated_specs.push((
            "negative_frame_timestamp",
            serde_json::to_string(&ev_bad_ts)?,
        ));
    }

    let mut neg_map = serde_json::Map::new();
    for (name, payload) in &mutated_specs {
        let bad_p = work.join(format!("bad_{name}.json"));
        let bad_w = work.join(format!("bad_{name}.wav"));
        std::fs::write(&bad_p, payload.as_bytes())?;
        let out = run_fresh_qa_subcommand(
            exe,
            &[
                "measured-harmonics",
                "render-bundle",
                bad_p.to_str().ok_or("Non-UTF8 bad json")?,
                bad_w.to_str().ok_or("Non-UTF8 bad wav")?,
            ],
        )?;
        if out.status.success() {
            return Err(format!("Negative case '{name}' unexpectedly succeeded!").into());
        }
        if bad_w.exists() {
            return Err(format!("Negative case '{name}' unexpectedly wrote output WAV!").into());
        }
        neg_map.insert(
            (*name).to_string(),
            serde_json::Value::String("REJECTED".to_string()),
        );
    }

    let bad_flag_wav = work.join("bad_flag.wav");
    let bad_flag = run_fresh_qa_subcommand(
        exe,
        &[
            "measured-harmonics",
            "render-bundle",
            iso_bundle_s,
            bad_flag_wav.to_str().ok_or("Non-UTF8 bad flag wav")?,
            "--bogus",
        ],
    )?;
    if bad_flag.status.success() {
        return Err("Unknown flag '--bogus' unexpectedly succeeded!".into());
    }
    neg_map.insert(
        "unknown_flag".to_string(),
        serde_json::Value::String("REJECTED".to_string()),
    );

    // 6. Controlled 4-way (static/dynamic x texture off/on) on Note 1 [0.06..0.56s]
    let note1_wav = work.join("note1.wav");
    let n1_end = ((0.60 * f64::from(rate)).round() as usize).min(fixture.len());
    let note1_ref = &fixture[..n1_end];
    write_mono_pcm16_from_f64(&note1_wav, rate, note1_ref)?;
    let ref_cent = simple_centroid_hz(note1_ref, rate);
    let note1_s = note1_wav.to_str().ok_or("Non-UTF8 note1 wav")?;

    let mut four_way = serde_json::Map::new();
    let mut distinct_hashes = std::collections::BTreeSet::new();
    let specs: &[(&str, &[&str])] = &[
        ("static_no_tex", &["--static-harmonics", "--no-texture"]),
        ("static_tex", &["--static-harmonics"]),
        ("dynamic_no_tex", &["--no-texture"]),
        ("dynamic_tex", &[]),
    ];
    for (label, extra) in specs {
        let c_p = work.join(format!("fw_{label}.json"));
        let w_p = work.join(format!("fw_{label}.wav"));
        let c_s = c_p.to_str().ok_or("Non-UTF8 4-way json")?;
        let w_s = w_p.to_str().ok_or("Non-UTF8 4-way wav")?;
        let mut cmd_args = vec![
            "measured-harmonics",
            "analyze-render",
            note1_s,
            c_s,
            w_s,
            "--f0",
            "220.0",
            "--start",
            "0.06",
            "--end",
            "0.56",
            "--adaptive-window",
            "--follow-pitch",
            "--compact",
        ];
        cmd_args.extend_from_slice(extra);
        let j_fw = run_fresh_qa_checked(exe, &cmd_args)?;
        let sha = j_fw
            .get("output_sha256")
            .and_then(serde_json::Value::as_str)
            .ok_or("Missing output_sha256 in analyze-render response")?
            .to_string();
        distinct_hashes.insert(sha.clone());
        let (_, s_fw_f32) = read_mono_wav_f32(&w_p)?;
        let s_fw: Vec<f64> = s_fw_f32.into_iter().map(f64::from).collect();
        four_way.insert(
            (*label).to_string(),
            serde_json::json!({
                "output_sha256": sha,
                "rms": round_places(slice_rms_f64(&s_fw), 6),
                "mid_centroid_hz": round_places(simple_centroid_hz(&s_fw, rate), 1),
            }),
        );
    }
    if distinct_hashes.len() != 4 {
        return Err(format!(
            "Expected 4 distinct outputs for 4-way control, got {} ({distinct_hashes:?})",
            distinct_hashes.len()
        )
        .into());
    }

    let bundle_bytes = bundle_bytes_vec.len();
    let report = serde_json::json!({
        "schema_version": 1,
        "evidence_class": "synthetic_software_evidence_only",
        "status": "PASS",
        "implementation": "pure_native_rust_spectracraft_qa",
        "note": "Deterministic synthetic 2-note string fixture only. Does NOT establish real-world acoustic proof, Rev 23 completion, or V18 human listening.",
        "fixture": {
            "sample_rate": rate,
            "duration_s": dur_s,
            "samples": fixture.len(),
            "notes": "220.0 Hz [0.06..0.56s], silence gap [0.56..0.96s], 329.63 Hz [0.96..1.50s]",
            "note1_mid_centroid_hz": round_places(ref_cent, 1),
        },
        "blind_replay": {
            "events_count": j1.get("events_count").cloned().unwrap_or(serde_json::Value::Null),
            "auto_reconstruct_sha256": j1.get("output_sha256").cloned().unwrap_or(serde_json::Value::Null),
            "isolated_replay_sha256": j_rep.get("output_sha256").cloned().unwrap_or(serde_json::Value::Null),
            "second_run_sha256": j2.get("output_sha256").cloned().unwrap_or(serde_json::Value::Null),
            "wav_file_sha256_match": true,
            "samples_bit_identical": true,
            "gap_max_abs": f64::from(gap_max_abs),
            "empty_bundle_exact_silence": true,
            "cue_bytes": bundle_bytes,
            "cue_bytes_per_s": round_places((bundle_bytes as f64) / dur_s.max(1.0e-6), 1),
            "auto_reconstruct_ms": round_places(auto_ms, 2),
            "isolated_replay_ms": round_places(replay_ms, 2),
        },
        "negative_rejections": serde_json::Value::Object(neg_map),
        "controlled_4way_synthetic_only": serde_json::Value::Object(four_way),
    });

    let serialized = format!("{}\n", serde_json::to_string_pretty(&report)?);
    if let Some(out_p) = json_out {
        write_bytes_atomic(out_p, serialized.as_bytes())?;
    }
    print!("{serialized}");
    Ok(())
}
