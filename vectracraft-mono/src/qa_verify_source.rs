// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dry-performance source verification orchestrator (`verify_for_source`),
//! peeled from `qa.rs`.

use std::fmt::Write as _;
use std::path::Path;

use vx_qa::qa::{read_audio, signal_stats, write_float_wav_unscaled, write_new};

use crate::reperform::{independent_pitch_check, EvidenceStatus, Performance, VoicingControls};
use crate::Result;

pub fn verify_for_source(
    input: &Path,
    out: &Path,
    source_index: Option<usize>,
) -> Result<serde_json::Value> {
    let before_bytes = std::fs::read(input)?;
    let source_sha256 = crate::digest::sha256(&before_bytes);
    let (spec, source) = read_audio(input)?;
    if spec.channels != 1 {
        return Err("Expected mono WAV for source verification".into());
    }
    let rate = spec.sample_rate;
    let duration_s = source.len() as f64 / f64::from(rate);

    let sources = crate::studio_catalog::load_source_catalog_from_disk_or_embedded();
    let selected_source = match source_index {
        Some(idx) => Some(crate::studio_catalog::get_validated_source(&sources, idx)?),
        None => None,
    };
    let cues = if let Some(entry) = selected_source {
        let (perf, _label) = crate::reperform::analyze_for_source(&source, rate, entry)?;
        perf
    } else {
        crate::reperform::analyze_guitar(&source, rate)?
    };
    std::fs::create_dir(out)?;
    let cues_path = out.join("cues.json");
    write_new(&cues_path, &serde_json::to_vec_pretty(&cues)?)?;

    // Strict source-free cue-only rerun check from disk.
    let reloaded: Performance = serde_json::from_reader(std::fs::File::open(&cues_path)?)?;
    reloaded.validate_source_free_packet()?;
    let (dry_a, dry_b) = if let Some(entry) = selected_source {
        let voicing = VoicingControls::default();
        (
            reloaded.synthesize_dry_for_source_with_voicing(entry, &voicing)?,
            reloaded.synthesize_dry_for_source_with_voicing(entry, &voicing)?,
        )
    } else {
        (reloaded.synthesize_dry()?, reloaded.synthesize_dry()?)
    };
    let cue_only_rerun_identical = dry_a == dry_b;
    let full_duration_match = dry_a.len() == source.len();
    let all_finite = dry_a.iter().all(|v| v.is_finite());
    let (dry_peak, dry_peak_dbfs, dry_rms_dbfs) = signal_stats(&dry_a);
    let (src_peak, src_peak_dbfs, src_rms_dbfs) = signal_stats(&source);
    let headroom_ok = dry_peak < 1.0;

    if !cue_only_rerun_identical || !full_duration_match || !all_finite || !headroom_ok {
        return Err(
            "Dry candidate failed determinism, duration, finiteness, or headroom check".into(),
        );
    }

    let dry_path = out.join("dry-candidate.wav");
    if selected_source.is_some() {
        crate::write_wav(rate, &dry_a, &dry_path)?;
    } else {
        reloaded.write_dry_wav(&dry_path)?;
    }
    let dry_sha256 = crate::digest::sha256(&std::fs::read(&dry_path)?);

    // Independent pitch and envelope checks (never folds octave errors or counts unresolved as pass).
    let full_check = independent_pitch_check(&source, &dry_a, rate, 0.0, duration_s)?;
    let window_20_27 = if duration_s >= 27.0 {
        Some(independent_pitch_check(&source, &dry_a, rate, 20.0, 27.0)?)
    } else {
        None
    };

    // Inspect 25.0-26.0 s evidence without modifying the cue packet.
    let transition_25_26 = if duration_s >= 26.0 {
        let frames: Vec<_> = reloaded
            .frame_evidence()
            .iter()
            .filter(|f| (25.0..=26.0).contains(&f.time_s))
            .collect();
        let sup = frames
            .iter()
            .filter(|f| f.status == EvidenceStatus::Supported)
            .count();
        let unc = frames
            .iter()
            .filter(|f| f.status == EvidenceStatus::Uncertain)
            .count();
        let oot = frames
            .iter()
            .filter(|f| f.status == EvidenceStatus::OutOfTarget)
            .count();
        let sil = frames
            .iter()
            .filter(|f| f.status == EvidenceStatus::Silence)
            .count();
        let multi_hyp = frames.iter().filter(|f| f.hypotheses.len() >= 2).count();
        Some(serde_json::json!({
            "window_s": [25.0, 26.0],
            "frames": frames.len(),
            "supported": sup,
            "uncertain": unc,
            "out_of_target": oot,
            "silence": sil,
            "frames_with_competing_hypotheses": multi_hyp
        }))
    } else {
        None
    };

    // Level-matched A/B WAV: Original + 0.8 s silence + RMS-matched Dry candidate.
    let rms_of = |x: &[f32]| {
        (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len().max(1) as f64).sqrt()
    };
    let src_rms = rms_of(&source);
    let dry_rms = rms_of(&dry_a);
    let dry_match_gain = if dry_rms > 1e-12 && src_rms > 1e-12 {
        (src_rms / dry_rms).clamp(0.125, 8.0) as f32
    } else {
        1.0
    };
    let ab_peak = (src_peak as f32).max(dry_peak as f32 * dry_match_gain);
    let ab_headroom = if ab_peak > 0.89 { 0.89 / ab_peak } else { 1.0 };
    let gap = (rate as f64 * 0.8).round() as usize;
    let mut ab = Vec::with_capacity(source.len() * 2 + gap);
    ab.extend(source.iter().map(|&v| v * ab_headroom));
    ab.extend(std::iter::repeat_n(0_f32, gap));
    ab.extend(dry_a.iter().map(|&v| v * dry_match_gain * ab_headroom));
    write_float_wav_unscaled(rate, &ab, &out.join("ab-original-vs-dry-candidate.wav"))?;

    // Same-scale waveforms and spectrograms.
    let shared_peak = (src_peak as f32).max(dry_peak as f32).max(0.05);
    let wf_full = crate::figures::waveform_panels(
        &[
            ("Original (reference)", &source, 0.0, duration_s),
            (
                "Dry candidate (cue-only synthesis)",
                &dry_a,
                0.0,
                duration_s,
            ),
        ],
        rate,
        shared_peak,
    )?;
    write_new(&out.join("waveforms-full.svg"), wf_full.as_bytes())?;
    let sp_full = crate::figures::heatmap(
        &[
            ("Original (reference)", &source, 0.0, duration_s),
            (
                "Dry candidate (cue-only synthesis)",
                &dry_a,
                0.0,
                duration_s,
            ),
        ],
        rate,
        (-104., -29.),
        &[],
    )?;
    write_new(&out.join("spectrograms-full.svg"), sp_full.as_bytes())?;

    if duration_s >= 27.0 {
        let wf_20_27 = crate::figures::waveform_panels(
            &[
                ("Original (20–27 s)", &source, 20.0, 27.0),
                ("Dry candidate (20–27 s)", &dry_a, 20.0, 27.0),
            ],
            rate,
            shared_peak,
        )?;
        write_new(&out.join("waveforms-20-27s.svg"), wf_20_27.as_bytes())?;
        let sp_20_27 = crate::figures::heatmap(
            &[
                ("Original (20–27 s)", &source, 20.0, 27.0),
                ("Dry candidate (20–27 s)", &dry_a, 20.0, 27.0),
            ],
            rate,
            (-104., -29.),
            &[],
        )?;
        write_new(&out.join("spectrograms-20-27s.svg"), sp_20_27.as_bytes())?;
        let sp_25_26 = crate::figures::heatmap(
            &[
                (
                    "Original (25.0–26.0 s transition detail)",
                    &source,
                    25.0,
                    26.0,
                ),
                (
                    "Dry candidate (25.0–26.0 s transition detail)",
                    &dry_a,
                    25.0,
                    26.0,
                ),
            ],
            rate,
            (-104., -29.),
            &[],
        )?;
        write_new(&out.join("spectrograms-25-26s.svg"), sp_25_26.as_bytes())?;
    }

    let source_unchanged = std::fs::read(input)? == before_bytes;
    if !source_unchanged {
        return Err("Source file changed during guitar verification".into());
    }

    let summary = reloaded.summary();
    let full_agreed_of_resolved_pct = if full_check.both_resolved_frames > 0 {
        Some(
            100.0 * full_check.agreed_within_100_cents as f64
                / full_check.both_resolved_frames as f64,
        )
    } else {
        None
    };
    let full_agreed_of_total_pct = if full_check.total_frames > 0 {
        Some(100.0 * full_check.agreed_within_100_cents as f64 / full_check.total_frames as f64)
    } else {
        None
    };

    let result = serde_json::json!({
        "audio_status": "candidate only (pending human listening review)",
        "dry_review_status": crate::capture::DryReviewStatus::NotReviewed.label(),
        "listening_verdict": "Not reviewed — automated environment cannot listen",
        "source_path": input.display().to_string(),
        "source_sha256": source_sha256,
        "source_unchanged": source_unchanged,
        "sample_rate": rate,
        "samples": source.len(),
        "duration_s": duration_s,
        "dry_candidate_sha256": dry_sha256,
        "cue_only_rerun_identical": cue_only_rerun_identical,
        "full_duration_match": full_duration_match,
        "headroom_ok": headroom_ok,
        "source_peak_dbfs": src_peak_dbfs,
        "source_rms_dbfs": src_rms_dbfs,
        "dry_peak_dbfs": dry_peak_dbfs,
        "dry_rms_dbfs": dry_rms_dbfs,
        "ab_dry_match_gain_db": 20. * f64::from(dry_match_gain).log10(),
        "ab_common_headroom_gain_db": 20. * f64::from(ab_headroom).log10(),
        "cue_summary": summary,
        "independent_pitch_full": full_check,
        "independent_pitch_full_agreed_of_resolved_pct": full_agreed_of_resolved_pct,
        "independent_pitch_full_agreed_of_total_pct": full_agreed_of_total_pct,
        "independent_pitch_20_27s": window_20_27,
        "transition_25_26s": transition_25_26,
    });

    write_new(
        &out.join("verification.json"),
        serde_json::to_string_pretty(&result)?.as_bytes(),
    )?;

    let mut md = String::new();
    writeln!(md, "# VectraCraft — Dry Guitar Verification Report")?;
    writeln!(md)?;
    writeln!(
        md,
        "**Audio status:** Candidate only. No human listening was performed in this run; objective measurements do not certify perceived phrasing, tone, or musical quality."
    )?;
    writeln!(md)?;
    writeln!(md, "## Integrity & Determinism")?;
    writeln!(
        md,
        "- Source SHA-256: `{}` (verified unchanged)",
        source_sha256
    )?;
    writeln!(
        md,
        "- Sample rate / duration: {} Hz, {} samples ({:.3} s)",
        rate,
        source.len(),
        duration_s
    )?;
    writeln!(
        md,
        "- Cue-only rerun bit-identical: `{}`",
        cue_only_rerun_identical
    )?;
    writeln!(
        md,
        "- Dry candidate peak / RMS: {} / {} (headroom < 0 dBFS: `{}`)",
        dry_peak_dbfs.map_or("silence".into(), |v| format!("{v:+.2} dBFS")),
        dry_rms_dbfs.map_or("silence".into(), |v| format!("{v:+.2} dBFS")),
        headroom_ok
    )?;
    writeln!(md)?;
    writeln!(md, "## Cue & Evidence Separation")?;
    writeln!(
        md,
        "- Notes: {}, auto-detected re-picks: {}, overlapping-ringing notes: {}",
        summary.note_count, summary.total_repicks, summary.overlapping_ring_notes
    )?;
    writeln!(
        md,
        "- 5 ms frame evidence: {} supported, {} uncertain (abstained), {} out-of-target, {} silence",
        summary.supported_frames,
        summary.uncertain_frames,
        summary.out_of_target_frames,
        summary.silence_frames
    )?;
    writeln!(md)?;
    writeln!(
        md,
        "## Independent Pitch & Envelope Check (10 ms grid; no octave folding)"
    )?;
    writeln!(
        md,
        "- Full track (0–{:.3} s): {} agreed <=100 cents out of {} jointly resolved ({}), out of {} total evaluated ({}), {} unresolved (ref-only {}, dry-only {}, both {}), {} octave errors, {} non-octave disagreements, envelope corr = {}",
        duration_s,
        full_check.agreed_within_100_cents,
        full_check.both_resolved_frames,
        full_agreed_of_resolved_pct.map_or("n/a".into(), |v| format!("{v:.1}%")),
        full_check.total_frames,
        full_agreed_of_total_pct.map_or("n/a".into(), |v| format!("{v:.1}%")),
        full_check.unresolved_frames,
        full_check.unresolved_reference,
        full_check.unresolved_dry,
        full_check.unresolved_both,
        full_check.octave_errors,
        full_check.disagreed_non_octave,
        full_check
            .envelope_correlation
            .map_or("n/a".into(), |v| format!("{v:.4}"))
    )?;
    if let Some(w) = &window_20_27 {
        writeln!(
            md,
            "- 20–27 s window: {}/{} both resolved, {} agreed <=100 cents, {} octave errors, {} non-octave disagreements, {} unresolved (ref-only {}, dry-only {}, both {}), envelope corr = {}",
            w.both_resolved_frames,
            w.total_frames,
            w.agreed_within_100_cents,
            w.octave_errors,
            w.disagreed_non_octave,
            w.unresolved_frames,
            w.unresolved_reference,
            w.unresolved_dry,
            w.unresolved_both,
            w.envelope_correlation
                .map_or("n/a".into(), |v| format!("{v:.4}"))
        )?;
    }
    writeln!(md)?;
    writeln!(md, "## What These Comparisons Show & Cannot Establish")?;
    writeln!(
        md,
        "- **Shown:** Deterministic source-free cue rendering, full-track duration and headroom, separated evidence categories, shared-scale waveform/envelope alignment, and independent frame-level pitch agreement vs. explicit octave errors and unresolved frames."
    )?;
    writeln!(
        md,
        "- **Not established:** Perceived guitar realism, pick feel, vibrato naturalness, or whether abstained transitions (such as near 25.5 s) sound musically acceptable. Human auditioning of `ab-original-vs-dry-candidate.wav` and `dry-candidate.wav` is required before approving the dry performance."
    )?;
    write_new(&out.join("report.md"), md.as_bytes())?;

    Ok(result)
}
