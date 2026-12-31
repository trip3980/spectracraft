// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Guitar boundary, legacy analysis, and variant comparison QA harnesses.
use super::{
    read_audio, read_bounded_json_bytes, signal_stats, write_float_wav_unscaled, write_new,
    MAX_QA_JSON_BYTES,
};
use crate::Result;
use std::path::Path;

pub fn guitar_boundaries(root: &Path) -> Result<serde_json::Value> {
    use crate::reperform::{BoundaryPatch, Performance};
    let source_path = root.join("original.wav");
    let source_bytes = std::fs::read(&source_path)?;
    let (spec, source) = read_audio(&source_path)?;
    if spec.channels != 1 {
        return Err("Expected mono guitar source".into());
    }
    let cue_path = root.join("work/new_performance.json");
    let cue_bytes = read_bounded_json_bytes(&cue_path, MAX_QA_JSON_BYTES, "Guitar cues JSON")?;
    let cues: Performance = serde_json::from_slice(&cue_bytes)?;
    let before = serde_json::to_value(&cues)?;
    let restored = cues.restore_subharmonic_ranges(
        &source,
        spec.sample_rate,
        &[[6.105, 6.185], [13.270, 13.355], [25.690, 25.790]],
    )?;
    let ranges = [
        (5.500, 5.510, 873.),
        (5.965, 5.975, 977.),
        (11.385, 11.395, 589.),
        (12.750, 12.785, 660.),
        (31.500, 31.515, 738.),
    ];
    let patches: Vec<_> = ranges
        .iter()
        .map(|&(start_s, end_s, approximate_hz)| BoundaryPatch {
            start_s,
            end_s,
            approximate_hz,
        })
        .collect();
    let fixed = restored.patch_boundaries(&source, spec.sample_rate, &patches)?;
    let after = serde_json::to_value(&fixed)?;
    let archived_path = root.join("work/dry-candidate/new_performance.json");
    let archived_bytes =
        read_bounded_json_bytes(&archived_path, MAX_QA_JSON_BYTES, "Archived cues JSON")?;
    let archived: serde_json::Value = serde_json::from_slice(&archived_bytes)?;
    let mut unchanged = true;
    let mut max_pitch_delta = 0_f64;
    let a = after["notes"].as_array().ok_or("Missing notes")?;
    let b = before["notes"].as_array().ok_or("Missing original notes")?;
    let expected = archived["notes"]
        .as_array()
        .ok_or("Missing archived notes")?;
    if a.len() != b.len() || a.len() != expected.len() {
        return Err("Boundary event count changed".into());
    }
    for ((new, old), reference) in a.iter().zip(b).zip(expected) {
        for key in ["start", "end", "level_steps", "shape", "re_picks"] {
            unchanged &= new[key] == old[key];
        }
        let pitches = new["hz"].as_array().ok_or("Missing candidate pitches")?;
        let expected = reference["hz"]
            .as_array()
            .ok_or("Missing archived pitches")?;
        if pitches.len() != expected.len() {
            return Err("Pitch trajectory length changed".into());
        }
        for (p, q) in pitches.iter().zip(expected) {
            let pv = p.as_f64().ok_or("Non-numeric candidate pitch")?;
            let qv = q.as_f64().ok_or("Non-numeric archived pitch")?;
            max_pitch_delta = max_pitch_delta.max((pv - qv).abs());
        }
    }
    let unchanged_source = std::fs::read(&source_path)? == source_bytes;
    Ok(
        serde_json::json!({"source_sha256":crate::digest::sha256(&source_bytes),"source_unchanged":unchanged_source,"non_pitch_cues_unchanged":unchanged,"max_pitch_difference_vs_archived_hz":max_pitch_delta,"before_jumps":cues.boundary_evidence(&source,spec.sample_rate)?.len(),"restored_jumps":restored.boundary_evidence(&source,spec.sample_rate)?.len(),"after_jumps":fixed.boundary_evidence(&source,spec.sample_rate)?.len(),"passed":unchanged&&unchanged_source&&max_pitch_delta<1e-8}),
    )
}

pub fn guitar_legacy(root: &Path) -> Result<serde_json::Value> {
    let source = root.join("original.wav");
    let bytes = std::fs::read(&source)?;
    let (s, x) = read_audio(&source)?;
    let p = crate::reperform::analyze_guitar_legacy(&x, s.sample_rate)?;
    let new = serde_json::to_value(&p)?;
    let old_path = root.join("work/new_performance.json");
    let old_bytes = read_bounded_json_bytes(&old_path, MAX_QA_JSON_BYTES, "Archived cues JSON")?;
    let old: serde_json::Value = serde_json::from_slice(&old_bytes)?;
    let a = new["notes"].as_array().ok_or("Missing candidate notes")?;
    let b = old["notes"].as_array().ok_or("Missing archived notes")?;
    let mut boundary = a.len() == b.len();
    let mut pitch = 0_f64;
    let mut level = 0_f64;
    for (a, b) in a.iter().zip(b) {
        boundary &= a["start"] == b["start"] && a["end"] == b["end"];
        let aa = a["hz"].as_array().ok_or("Missing candidate hz")?;
        let bb = b["hz"].as_array().ok_or("Missing archived hz")?;
        boundary &= aa.len() == bb.len();
        for (a, b) in aa.iter().zip(bb) {
            let av = a.as_f64().ok_or("Non-numeric candidate hz")?;
            let bv = b.as_f64().ok_or("Non-numeric archived hz")?;
            pitch = pitch.max((av - bv).abs());
        }
        let acc_a = a["accent"].as_f64().ok_or("Non-numeric candidate accent")?;
        let acc_b = b["accent"].as_f64().ok_or("Non-numeric archived accent")?;
        level = level.max((acc_a - acc_b).abs());
    }
    let rendered = p.synthesize_dry()?;
    let unchanged = bytes == std::fs::read(&source)?;
    Ok(
        serde_json::json!({"archived_events":b.len(),"rust_events":a.len(),"boundaries_identical":boundary,"max_pitch_difference_hz":pitch,"max_accent_difference":level,"source_unchanged":unchanged,"fresh_render_finite":rendered.iter().all(|v|v.is_finite()),"passed":boundary&&pitch<=0.01&&level<=0.0001&&unchanged}),
    )
}

/// Export selected post-dry-review guitar variants (`all` or comma-separated subset of
/// `original,natural,digital,analog,expressive`) with matching waveforms, spectrograms,
/// and a technical comparison report. Never overwrites the source audio.
pub fn export_guitar_variants(
    input: &Path,
    cues_path: &Path,
    out: &Path,
    selection: &str,
    review: crate::capture::DryReviewStatus,
) -> Result<serde_json::Value> {
    use crate::capture::{render_guitar_variant_checked, DryReviewStatus, ExportVariant};
    use crate::reperform::Performance;
    use std::fmt::Write as _;

    if review != DryReviewStatus::ApprovedByHuman {
        return Err(
            "Variant export blocked: dry performance is Not reviewed. No numerical score can approve the dry take; explicit human review is required."
                .into(),
        );
    }

    let variants = ExportVariant::parse_selection(selection)?;
    let before_bytes = std::fs::read(input)?;
    let source_sha256 = crate::digest::sha256(&before_bytes);
    let (spec, source) = read_audio(input)?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for guitar variant export".into());
    }
    let cue_bytes = read_bounded_json_bytes(cues_path, MAX_QA_JSON_BYTES, "Cue file")?;
    let cues: Performance = serde_json::from_slice(&cue_bytes)?;
    cues.validate_source_free_packet()?;
    if cues.rate() != spec.sample_rate || cues.samples() != source.len() {
        return Err("Cue packet rate and sample count must match the original WAV".into());
    }
    // Verify cue-only dry render is deterministic before exporting capture variants.
    let dry_a = cues.synthesize_dry()?;
    let dry_b = cues.synthesize_dry()?;
    if dry_a != dry_b {
        return Err("Cue-only dry render was not deterministic".into());
    }

    std::fs::create_dir(out)?;
    let rate = spec.sample_rate;
    let duration_s = source.len() as f64 / f64::from(rate);

    let mut rendered: Vec<(ExportVariant, Vec<f32>, serde_json::Value)> = Vec::new();
    for variant in variants {
        let filename = format!("{}.wav", variant.slug());
        let file_path = out.join(&filename);
        let wave = render_guitar_variant_checked(review, variant, &source, &cues)?;
        if variant == ExportVariant::Original {
            // Preserve the exact original WAV bytes untouched.
            write_new(&file_path, &before_bytes)?;
        } else {
            write_float_wav_unscaled(rate, &wave, &file_path)?;
        }
        let sha256 = crate::digest::sha256(&std::fs::read(&file_path)?);
        let (peak, peak_dbfs, rms_dbfs) = signal_stats(&wave);
        let headroom_db = (peak > 0.).then(|| -20. * peak.log10());
        let entry = serde_json::json!({
            "variant": variant.slug(),
            "label": variant.label(),
            "file": filename,
            "sha256": sha256,
            "samples": wave.len(),
            "sample_rate": rate,
            "unmastered": true,
            "peak_linear": peak,
            "peak_dbfs": peak_dbfs,
            "rms_dbfs": rms_dbfs,
            "headroom_below_0dbfs_db": headroom_db,
            "unchanged_copy_of_original": variant == ExportVariant::Original && sha256 == source_sha256,
        });
        rendered.push((variant, wave, entry));
    }

    // Build shared-scale full-track and detail waveforms & spectrograms across selected variants.
    let shared_peak = rendered
        .iter()
        .flat_map(|(_, w, _)| w.iter())
        .map(|v| v.abs())
        .fold(0.05_f32, f32::max);
    let (detail_lo, detail_hi) = if duration_s >= 27.0 {
        (20.0, 27.0)
    } else {
        (duration_s * 0.25, duration_s * 0.75)
    };
    let full_panels: Vec<(&str, &[f32], f64, f64)> = rendered
        .iter()
        .map(|(v, w, _)| (v.label(), w.as_slice(), 0.0, duration_s))
        .collect();
    let detail_panels: Vec<(&str, &[f32], f64, f64)> = rendered
        .iter()
        .map(|(v, w, _)| (v.label(), w.as_slice(), detail_lo, detail_hi))
        .collect();

    let wf_full = crate::figures::waveform_panels(&full_panels, rate, shared_peak)?;
    write_new(&out.join("waveforms-full.svg"), wf_full.as_bytes())?;
    let wf_detail = crate::figures::waveform_panels(&detail_panels, rate, shared_peak)?;
    write_new(&out.join("waveforms-detail.svg"), wf_detail.as_bytes())?;
    let sp_full = crate::figures::heatmap(&full_panels, rate, (-104., -29.), &[])?;
    write_new(&out.join("spectrograms-full.svg"), sp_full.as_bytes())?;
    let sp_detail = crate::figures::heatmap(&detail_panels, rate, (-104., -29.), &[])?;
    write_new(&out.join("spectrograms-detail.svg"), sp_detail.as_bytes())?;

    let source_unchanged = std::fs::read(input)? == before_bytes;
    if !source_unchanged {
        return Err("Source file changed during variant export".into());
    }

    let entries: Vec<serde_json::Value> = rendered.iter().map(|(_, _, e)| e.clone()).collect();
    let manifest = serde_json::json!({
        "audio_status": "candidate exports (pending human dry-review & listening)",
        "selection": selection,
        "source_sha256": source_sha256,
        "source_unchanged": source_unchanged,
        "detail_window_s": [detail_lo, detail_hi],
        "shared_waveform_scale_linear": shared_peak,
        "shared_spectrogram_scale_dbfs": [-104, -29],
        "exports": entries,
    });
    write_new(
        &out.join("variants-manifest.json"),
        serde_json::to_string_pretty(&manifest)?.as_bytes(),
    )?;

    let mut md = String::new();
    writeln!(md, "# VectraCraft — Guitar Variant Comparison Report")?;
    writeln!(md)?;
    writeln!(
        md,
        "**Status:** Unmastered candidate exports. Automated builds cannot audition audio; dry-performance listening review is required before treating any capture variant as approved."
    )?;
    writeln!(md)?;
    writeln!(md, "## Exported Versions (Selection: `{selection}`)")?;
    for (_, _, e) in &rendered {
        writeln!(
            md,
            "- **{}** (`{}`): peak {}, RMS {}, SHA-256 `{}`",
            e["label"].as_str().unwrap_or(""),
            e["file"].as_str().unwrap_or(""),
            e["peak_dbfs"]
                .as_f64()
                .map_or("silence".into(), |v| format!("{v:+.2} dBFS")),
            e["rms_dbfs"]
                .as_f64()
                .map_or("silence".into(), |v| format!("{v:+.2} dBFS")),
            e["sha256"].as_str().unwrap_or("")
        )?;
    }
    writeln!(md)?;
    writeln!(md, "## Signal Paths")?;
    writeln!(
        md,
        "- **Original**: Byte-for-byte unchanged copy of the input WAV."
    )?;
    writeln!(
        md,
        "- **Natural**: Clean open-back combo voicing into a padded 10 × 10 × 9 ft image-source room (heavy treatment on walls/ceiling, treated floor) captured by a labeled SM7-class cardioid dynamic approximation at ~2 ft (0.61 m). Not a measured unit impulse response."
    )?;
    writeln!(
        md,
        "- **Digital**: Clean direct/modeled linear buffer path with crisp high-frequency articulation and zero added room reflections."
    )?;
    writeln!(
        md,
        "- **Analog**: 2× oversampled asymmetric triode/transformer soft saturation, dynamic supply-sag envelope response on transients, passive tone stack, and close-miked damped booth capture. Adds zero synthetic 50/60 Hz hum or noise."
    )?;
    writeln!(
        md,
        "- **Expressive**: Mutates selected performance cues (dynamic phrasing contrast, accented pick harmonics, stronger re-picks, subtle delayed sustain vibrato on steady notes > 280 ms while leaving slides/bends untouched) *before* dry string synthesis and Natural amp-to-mic capture."
    )?;
    writeln!(md)?;
    writeln!(md, "## What Each Comparison Shows & Cannot Establish")?;
    writeln!(
        md,
        "- **Waveforms (`waveforms-full.svg`, `waveforms-detail.svg`)** share one linear amplitude scale (`±{shared_peak:.3}`) so relative peak headroom, transient envelopes, supply-sag compression (Analog), and expanded phrasing dynamics (Expressive) are directly visible without per-panel auto-scaling."
    )?;
    writeln!(
        md,
        "- **Spectrograms (`spectrograms-full.svg`, `spectrograms-detail.svg`)** share one fixed dBFS color scale (`-104` to `-29 dBFS`, `0–8 kHz`) so cabinet/mic rolloff (Natural), extended clean top end (Digital), nonlinear harmonic generation (Analog), and pre-capture vibrato/accent modulation (Expressive) can be compared directly against Original."
    )?;
    writeln!(
        md,
        "- **What these plots and metrics cannot establish:** Perceptual realism of the amp/mic approximation, preference between Analog and Natural warmth, or whether Expressive phrasing feels musical. Those require human listening on calibrated playback."
    )?;
    write_new(&out.join("technical-report.md"), md.as_bytes())?;

    Ok(manifest)
}
