// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Studio catalog, capture, pipeline, dry region edit, and export QA CLI subcommands.
use super::*;

pub(super) fn parse_pattern(s: &str) -> Option<studio_catalog::Pattern> {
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

pub(super) fn pattern_key(p: studio_catalog::Pattern) -> &'static str {
    match p {
        studio_catalog::Pattern::Omni => "omni",
        studio_catalog::Pattern::WideCardioid => "wide_cardioid",
        studio_catalog::Pattern::Cardioid => "cardioid",
        studio_catalog::Pattern::Supercardioid => "supercardioid",
        studio_catalog::Pattern::Hypercardioid => "hypercardioid",
        studio_catalog::Pattern::Figure8 => "figure8",
    }
}

pub(super) fn room_preset_key(p: studio_catalog::RoomPreset) -> &'static str {
    match p {
        studio_catalog::RoomPreset::Small => "small",
        studio_catalog::RoomPreset::Medium => "medium",
        studio_catalog::RoomPreset::Large => "large",
        studio_catalog::RoomPreset::Open => "open",
        studio_catalog::RoomPreset::Direct => "direct",
    }
}

pub(super) fn parse_room_preset(s: &str) -> Result<studio_catalog::RoomPreset> {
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

pub(super) fn parse_pitch_placement_mode(
    s: &str,
) -> Result<vectracraft_mono::reperform::PitchPlacementMode> {
    match s.to_ascii_lowercase().as_str() {
        "off" | "a0" => Ok(vectracraft_mono::reperform::PitchPlacementMode::Off),
        "on" | "a1" => Ok(vectracraft_mono::reperform::PitchPlacementMode::On),
        other => Err(format!(
            "Invalid --pitch-placement mode '{other}'; expected 'off' (A0) or 'on' (A1)"
        )
        .into()),
    }
}

pub(super) fn source_symbol_key(sym: studio_catalog::SourceSymbol) -> &'static str {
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

pub(super) fn studio_catalogs() -> Result<()> {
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
                "capability_descriptor": vectracraft_mono::reperform::describe_source_capability(&s),
                "regen_model": {
                    "model_id": s.regen_model.model_id,
                    "model_label": s.regen_model.model_label,
                    "family_kind": s.regen_model.family_kind.id_str(),
                    "analysis_capability": vectracraft_mono::reperform::source_analysis_capability(&s),
                    "analyzer_label": vectracraft_mono::reperform::source_analysis_capability(&s).analyzer_label(),
                    "capability_descriptor": vectracraft_mono::reperform::describe_source_capability(&s),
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
        "loose_profiles": vectracraft_mono::reference_profiles::loose_profile_library(),
        "catalog_provenance": {
            "engine": "vectracraft-mono::studio_catalog (Rust + offline capture-reference)",
            "source_count": source_count,
            "mic_count": studio_catalog::mic_catalog().len(),
            "surface_count": studio_catalog::surface_catalog().len(),
            "mic_archive_note": "972 microphones across 88 brands recovered offline from Mic Archive (939 with digitized curves, 667 with published off-axis polar tables) + 32 architectural 6-band acoustic material profiles in capture-reference. Zero runtime network dependency; published specs/curves are reference only, never measured emulations."
        }
    }))
}

pub(super) fn parse_finite_f32(val: &serde_json::Value, field: &str) -> Result<f32> {
    let v = val
        .as_f64()
        .ok_or_else(|| format!("{field} must be a finite number"))?;
    if !v.is_finite() {
        return Err(format!("{field} must be a finite number").into());
    }
    Ok(v as f32)
}

pub(super) fn parse_studio_rig_config(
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

pub(super) fn studio_analysis(config_path: &Path) -> Result<()> {
    let cfg: serde_json::Value = serde_json::from_reader(std::fs::File::open(config_path)?)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig = parse_studio_rig_config(&cfg, &sources, &mics, &surfaces)?;
    let analysis =
        vectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
    print_json(&analysis)
}

pub(super) fn studio_capture(input: &Path, config_path: &Path, out: &Path) -> Result<()> {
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
            let rendered = vectracraft_mono::capture::render_studio_rig_with_tail_order(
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
    vectracraft_mono::pipeline::write_wav_f32_atomic(out, spec.sample_rate, &mixed)?;

    let sha256 = vectracraft_mono::digest::sha256(&std::fs::read(out)?);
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
        vectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);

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

pub(super) fn render_dry_source(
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
    let performance: vectracraft_mono::reperform::Performance =
        serde_json::from_reader(std::io::BufReader::new(file))?;
    performance.validate_source_free_packet()?;
    let voicing: vectracraft_mono::reperform::VoicingControls = match voicing_path {
        Some(p) => serde_json::from_reader(std::fs::File::open(p)?)?,
        None => vectracraft_mono::reperform::VoicingControls::default(),
    };
    let samples = performance.synthesize_dry_for_source_with_voicing(source, &voicing)?;
    let summary =
        vectracraft_mono::reperform::measure_spectral_summary(&samples, performance.rate());
    let sha256 = vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out,
        performance.rate(),
        &samples,
    )?
    .sha256;
    let cues_sha256 = performance.evidence_sha256()?;
    let analysis_cap = vectracraft_mono::reperform::source_analysis_capability(source);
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
pub(super) fn dry_region_edit(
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
    let performance: vectracraft_mono::reperform::Performance =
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
    let voicing: vectracraft_mono::reperform::VoicingControls = match cfg.get("voicing") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid voicing object in dry-region-edit config: {e}"))?,
        _ => vectracraft_mono::reperform::VoicingControls::default(),
    };
    let edit_val = cfg.get("edit").cloned().unwrap_or(cfg.clone());
    let edit: vectracraft_mono::region_edit::DryRegionEdit = serde_json::from_value(edit_val)?;

    let res = vectracraft_mono::region_edit::apply_dry_region_edit(
        &cached_dry,
        &performance,
        source,
        &voicing,
        &edit,
    )?;

    let edited_sha256 = vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out_edited,
        spec.sample_rate,
        &res.edited_dry,
    )?
    .sha256;
    let before_sha256 = vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out_before,
        spec.sample_rate,
        &res.before_slice,
    )?
    .sha256;
    let after_sha256 = vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out_after,
        spec.sample_rate,
        &res.after_slice,
    )?
    .sha256;
    let spectral =
        vectracraft_mono::reperform::measure_spectral_summary(&res.edited_dry, spec.sample_rate);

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
pub(super) fn pipeline_render(cached_dry_path: &Path, cfg_path: &Path, out: &Path) -> Result<()> {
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
    let plugin_slot: vectracraft_mono::pipeline::PluginSlotConfig = match cfg.get("plugin_slot") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid plugin_slot object in pipeline-render config: {e}"))?,
        _ => vectracraft_mono::pipeline::PluginSlotConfig::default(),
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
    let pipe_cfg = vectracraft_mono::pipeline::PostDryPipelineConfig {
        mic_enabled,
        room_enabled,
        rig: rig.clone(),
        plugin_slot,
        preamp_drive,
    };

    let out_res = vectracraft_mono::pipeline::run_post_dry_pipeline(
        &cached_dry,
        spec.sample_rate,
        &pipe_cfg,
        &sources,
        &mics,
        &surfaces,
    );
    let wav_sha256 = vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out,
        spec.sample_rate,
        &out_res.samples,
    )?
    .sha256;
    let spectral =
        vectracraft_mono::reperform::measure_spectral_summary(&out_res.samples, spec.sample_rate);
    let acoustic_analysis =
        vectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);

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
pub(super) fn studio_prompt_render(cues_path: &Path, config_path: &Path, out: &Path) -> Result<()> {
    let cues_bytes = read_bounded_json_bytes(cues_path)?;
    let shape_sha256 = vectracraft_mono::digest::sha256(&cues_bytes);
    let performance: vectracraft_mono::reperform::Performance =
        serde_json::from_slice(&cues_bytes)?;
    performance.validate_source_free_packet()?;
    let cfg_bytes = read_bounded_json_bytes(config_path)?;
    let cfg: serde_json::Value = serde_json::from_slice(&cfg_bytes)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig = parse_studio_rig_config(&cfg, &sources, &mics, &surfaces)?;
    let voicing: vectracraft_mono::reperform::VoicingControls = match cfg.get("voicing") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone())
            .map_err(|e| format!("Invalid voicing object in studio-prompt-render config: {e}"))?,
        _ => vectracraft_mono::reperform::VoicingControls::default(),
    };
    let mic_enabled = match cfg.get("mic_enabled") {
        Some(v) => v.as_bool().ok_or("mic_enabled must be a boolean")?,
        None => true,
    };
    let room_enabled = match cfg.get("room_enabled") {
        Some(v) => v.as_bool().ok_or("room_enabled must be a boolean")?,
        None => true,
    };
    let plugin_slot: vectracraft_mono::pipeline::PluginSlotConfig = match cfg.get("plugin_slot") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone()).map_err(|e| {
            format!("Invalid plugin_slot object in studio-prompt-render config: {e}")
        })?,
        _ => vectracraft_mono::pipeline::PluginSlotConfig::default(),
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
    let pipe_cfg = vectracraft_mono::pipeline::PostDryPipelineConfig {
        mic_enabled,
        room_enabled,
        rig: rig.clone(),
        plugin_slot,
        preamp_drive,
    };
    let pipe_out = vectracraft_mono::pipeline::run_post_dry_pipeline(
        &dry_samples,
        performance.rate(),
        &pipe_cfg,
        &sources,
        &mics,
        &surfaces,
    );

    let captured_sha256 = vectracraft_mono::pipeline::write_wav_f32_atomic_with_hash(
        out,
        performance.rate(),
        &pipe_out.samples,
    )?
    .sha256;
    let acoustic_analysis =
        vectracraft_mono::acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
    let spectral = vectracraft_mono::reperform::measure_spectral_summary(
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

pub(super) fn reference_shape(
    input_wav: &Path,
    cues_path: &Path,
    source_idx: Option<usize>,
) -> Result<()> {
    let (spec, samples) = qa::read_audio(input_wav)?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for reference-shape".into());
    }
    let performance: vectracraft_mono::reperform::Performance =
        serde_json::from_reader(std::fs::File::open(cues_path)?)?;
    performance.validate_source_free_packet()?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let selected = match source_idx {
        Some(i) => Some(studio_catalog::get_validated_source(&sources, i)?),
        None => None,
    };
    let shape = vectracraft_mono::shape_profile::extract_reference_shape(
        &samples,
        spec.sample_rate,
        &performance,
        selected,
    )?;
    print_json(&shape)
}

pub(super) fn fixture(out: &Path) -> Result<()> {
    let (samples, mut meta) = qa::six_note();
    qa::write_wav_new_i16(48000, &samples, out)?;
    meta["sha256"] = vectracraft_mono::digest::sha256(&std::fs::read(out)?).into();
    print_json(&meta)
}

pub(super) fn gap_grid(input: &Path) -> Result<()> {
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
            let (rendered, status) =
                vectracraft_mono::gap::fill(&damaged, spec.sample_rate, channels, start, end, true);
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

pub(super) fn preflight(root: &Path) -> Result<()> {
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

pub(super) fn technical_report_cmd(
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
    let report = vectracraft_mono::technical_report::build_technical_report(
        &before,
        &after,
        sb.sample_rate,
        title,
        pipeline_label,
    )?;
    let json_bytes = serde_json::to_vec_pretty(&report)?;
    vectracraft_mono::report_export::atomic_write_bytes(out_json, &json_bytes)?;
    print_json(&report)
}

pub(super) fn export_report_cmd(report_json: &Path, out_path: &Path, format: &str) -> Result<()> {
    let report: vectracraft_mono::technical_report::TechnicalReport =
        serde_json::from_reader(std::fs::File::open(report_json)?)?;
    let receipt = vectracraft_mono::report_export::export_report(&report, out_path, format)?;
    print_json(&receipt)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn export_daw_cmd(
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
        vectracraft_mono::daw_bridge::EditorTarget::from_id(target_id).ok_or_else(|| {
            format!(
            "Unsupported DAW target '{target_id}' (expected audition, logic, daw, or soundcraft)"
        )
        })?;
    let bit_depth = vectracraft_mono::daw_bridge::ExportBitDepth::from_id(bit_depth_raw)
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
        let perf: vectracraft_mono::reperform::Performance =
            serde_json::from_reader(std::fs::File::open(cues_path)?)?;
        perf.validate_source_free_packet()?;
        vectracraft_mono::daw_bridge::markers_from_performance(&perf)
    } else {
        Vec::new()
    };

    // Never fabricate a default AudioPipelineEngine snapshot when actual render state is absent.
    let loaded_snapshot: Option<vectracraft_mono::pipeline::EngineStateSnapshot> =
        if let Some(state_path) = engine_state_json {
            let raw = std::fs::read_to_string(state_path)?;
            let mut validator =
                vectracraft_mono::pipeline::AudioPipelineEngine::new(dry_spec.sample_rate)?;
            validator.import_state_json(raw.as_bytes())?;
            Some(validator.snapshot_state())
        } else {
            None
        };
    let stems = [
        vectracraft_mono::daw_bridge::StemTrack {
            name: "Dry Take (Stage 1)",
            slug: "dry-take",
            samples: &dry_samples,
        },
        vectracraft_mono::daw_bridge::StemTrack {
            name: "Final Take (Stages 3-5)",
            slug: "final-take",
            samples: &final_samples,
        },
    ];
    let req = vectracraft_mono::daw_bridge::InterchangeExportRequest {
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
    let receipt = vectracraft_mono::daw_bridge::export_for_editor(out_dir, &req)?;
    print_json(&receipt)
}
