// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Baseline repeatability, measured-harmonics, vector-layer audit, and HDR solid QA subcommands.
use super::*;

pub(super) fn repeat_baseline_cmd(rest: &[&str]) -> Result<()> {
    let mut slot: Option<String> = None;
    let mut manifest_path =
        std::path::PathBuf::from(vectracraft_mono::baseline_repeatability::DEFAULT_MANIFEST_PATH);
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
        return Err("repeat-baseline requires --slot <SLOT|all>".into());
    };
    let report = vectracraft_mono::baseline_repeatability::run_repeat_baseline(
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

pub(super) fn measured_harmonics_analyze_render_cmd(
    input: &str,
    out_cues: &str,
    out_wav: &str,
    rest: &[&str],
) -> Result<()> {
    let mut start_s: Option<f64> = None;
    let mut end_s: Option<f64> = None;
    let mut f0_hz: Option<f64> = None;
    let mut cfg = vectracraft_mono::measured_harmonics::DynamicAnalysisConfig::default();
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
                gain_scale = rest
                    .get(i + 1)
                    .ok_or("Missing --gain-scale value")?
                    .parse()?;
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
        return Err(
            format!("Invalid --gain-scale value '{gain_scale}'; must be finite and >= 0").into(),
        );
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
        return Err(format!("max_harmonics must be in 1..=64, got {}", cfg.max_harmonics).into());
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
    let profile = vectracraft_mono::measured_harmonics::analyze_dynamic_performance_cues(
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
    let rendered = vectracraft_mono::measured_harmonics::render_dynamic_performance(
        &profile,
        samples.len(),
        enable_texture,
        force_static,
        gain_scale,
    )?;
    let synthesis_ms = t1.elapsed().as_secs_f64() * 1000.0;
    vectracraft_mono::write_wav(spec.sample_rate, &rendered, Path::new(out_wav))?;
    let out_sha = vectracraft_mono::app_session::sha256_f32_slice(&rendered);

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

pub(super) fn measured_harmonics_auto_reconstruct_cmd(
    input: &str,
    out_cues: &str,
    out_wav: &str,
    rest: &[&str],
) -> Result<()> {
    let mut cfg = vectracraft_mono::measured_harmonics::DynamicAnalysisConfig {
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
        return Err(format!("max_harmonics must be in 1..=64, got {}", cfg.max_harmonics).into());
    }
    let (spec, samples) = qa::read_audio(Path::new(input))?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for auto-reconstruct".into());
    }
    let dur_s = samples.len() as f64 / f64::from(spec.sample_rate);
    let t0 = std::time::Instant::now();
    let discovered =
        vectracraft_mono::measured_harmonics::detect_autonomous_events(&samples, spec.sample_rate);
    let mut events = Vec::new();
    for (s0, s1, f0_est) in &discovered {
        let prof = vectracraft_mono::measured_harmonics::analyze_dynamic_performance_cues(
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
    let bundle = vectracraft_mono::measured_harmonics::DynamicPerformanceBundle {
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
    let rendered =
        vectracraft_mono::measured_harmonics::render_blind_bundle(&bundle, enable_texture)?;
    let synthesis_ms = t1.elapsed().as_secs_f64() * 1000.0;
    vectracraft_mono::write_wav(spec.sample_rate, &rendered, Path::new(out_wav))?;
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
        "output_sha256": vectracraft_mono::app_session::sha256_f32_slice(&rendered),
    }))
}

pub(super) fn measured_harmonics_render_cues_cmd(
    cues_path: &str,
    out_wav: &str,
    rest: &[&str],
) -> Result<()> {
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
    let profile: vectracraft_mono::measured_harmonics::DynamicHarmonicProfile =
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
    let rendered = vectracraft_mono::measured_harmonics::render_dynamic_performance(
        &profile,
        n,
        enable_texture,
        false,
        1.0,
    )?;
    vectracraft_mono::pipeline::write_wav_f32_atomic(
        Path::new(out_wav),
        profile.sample_rate,
        &rendered,
    )?;
    print_json(&serde_json::json!({
        "status": "OK",
        "samples": rendered.len(),
        "output_sha256": vectracraft_mono::app_session::sha256_f32_slice(&rendered),
    }))
}

pub(super) fn measured_harmonics_render_bundle_cmd(
    bundle_path: &str,
    out_wav: &str,
    rest: &[&str],
) -> Result<()> {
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
    let bundle: vectracraft_mono::measured_harmonics::DynamicPerformanceBundle =
        serde_json::from_slice(&bytes)?;
    bundle.validate()?;
    let rendered =
        vectracraft_mono::measured_harmonics::render_blind_bundle(&bundle, enable_texture)?;
    vectracraft_mono::pipeline::write_wav_f32_atomic(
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
        "output_sha256": vectracraft_mono::app_session::sha256_f32_slice(&rendered),
    }))
}

pub(super) fn audit_vector_layer_cmd(rest: &[&str]) -> Result<()> {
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
        let sha = vectracraft_mono::app_session::sha256_f32_slice(&samples);
        let snap = vectracraft_mono::vector_audit::audit_mono_f32_buffer(
            &sha,
            &samples,
            spec.sample_rate,
            f0_override,
            vectracraft_mono::vector_audit::VectorLayerMixControls::default(),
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
        let report = vectracraft_mono::vector_audit::run_vector_layer_self_audit_suite();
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

pub(super) fn audit_hdr_solid_cmd(rest: &[&str]) -> Result<()> {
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
                    return Err("Invalid --dropout span (expected 0 <= START_S < END_S)".into());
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
                out_trash_wav = Some(rest.get(i + 1).ok_or("Missing --out-trash-wav path")?);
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
        let sha = vectracraft_mono::app_session::sha256_f32_slice(&samples);
        let controls = vectracraft_mono::book_priors::HdrSolidGradingControls {
            damaged_cutoff_hz: if cutoff_hz.is_finite() && cutoff_hz > 0.0 {
                cutoff_hz
            } else {
                0.0
            },
            dropout_window_s,
            ..vectracraft_mono::book_priors::HdrSolidGradingControls::default()
        };
        let (solid, trash, report) =
            vectracraft_mono::vector_audit::audit_hdr_solid_buffer_with_outputs(
                &sha,
                &samples,
                spec.sample_rate,
                prior_id,
                controls,
            )
            .ok_or("Audio buffer too short or unsupported sample rate for HDR solid audit")?;
        if let Some(dst_wav) = out_wav {
            vectracraft_mono::pipeline::write_wav_f32_atomic(
                Path::new(dst_wav),
                spec.sample_rate,
                &solid,
            )?;
        }
        if let Some(dst_trash) = out_trash_wav {
            vectracraft_mono::pipeline::write_wav_f32_atomic(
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
        let suite = vectracraft_mono::vector_audit::run_study12_hdr_solid_suite();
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
