// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Reference-shape, fixture, gap-grid, preflight, technical-report, and DAW export QA commands.
use super::*;

pub(super) fn reference_shape(
    input_wav: &Path,
    cues_path: &Path,
    source_idx: Option<usize>,
) -> Result<()> {
    let (spec, samples) = qa::read_audio(input_wav)?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for reference-shape".into());
    }
    let cues_bytes = read_bounded_json_bytes(cues_path)?;
    let performance: vectracraft_mono::reperform::Performance =
        serde_json::from_slice(&cues_bytes)?;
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
    let out_bytes = read_bounded_regular_bytes(out, MAX_QA_HASH_BYTES)?;
    meta["sha256"] = vectracraft_mono::digest::sha256(&out_bytes).into();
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
    let report_bytes = read_bounded_json_bytes(report_json)?;
    let report: vectracraft_mono::technical_report::TechnicalReport =
        serde_json::from_slice(&report_bytes)?;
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
        let cues_bytes = read_bounded_json_bytes(cues_path)?;
        let perf: vectracraft_mono::reperform::Performance = serde_json::from_slice(&cues_bytes)?;
        perf.validate_source_free_packet()?;
        vectracraft_mono::daw_bridge::markers_from_performance(&perf)
    } else {
        Vec::new()
    };

    // Never fabricate a default AudioPipelineEngine snapshot when actual render state is absent.
    let loaded_snapshot: Option<vectracraft_mono::pipeline::EngineStateSnapshot> =
        if let Some(state_path) = engine_state_json {
            let state_bytes = read_bounded_json_bytes(state_path)?;
            let mut validator =
                vectracraft_mono::pipeline::AudioPipelineEngine::new(dry_spec.sample_rate)?;
            validator.import_state_json(&state_bytes)?;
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
