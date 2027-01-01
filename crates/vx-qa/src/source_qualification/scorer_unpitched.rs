// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! TSV mismatch table formatter and independent RMS-envelope unpitched percussion scorer.

use super::super::types::{CaseMismatchTable, ExpectedEvent, UnpitchedHitCriteria};

fn sanitize_tsv_cell(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c == '\t' || c == '\r' || c == '\n' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    if matches!(
        cleaned.trim_start().chars().next(),
        Some('=' | '+' | '-' | '@')
    ) {
        format!("'{cleaned}")
    } else {
        cleaned
    }
}

pub(crate) fn format_mismatch_table_tsv(table: &CaseMismatchTable) -> String {
    let mut lines = Vec::new();
    lines.push(
        "section\tindex_or_detector\tkind\tonset_s\toffset_s\thz\toverlaps\tmono_matched\tmono_onset_s\tmono_offset_s\tmono_hz\tmono_onset_err_ms\tmono_offset_err_ms\tmono_cents_err\tmulti_matched\tmulti_onset_s\tmulti_offset_s\tmulti_hz\tclassification"
            .to_string(),
    );
    let opt_f = |v: Option<f64>| v.map_or_else(|| "-".to_string(), |x| format!("{x:.4}"));
    for row in &table.expected_notes {
        lines.push(format!(
            "expected\t{}\t{}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.expected_index,
            sanitize_tsv_cell(&row.kind),
            row.expected_onset_s,
            row.expected_offset_s,
            opt_f(row.expected_hz),
            row.overlaps_simultaneous_note,
            row.mono_matched,
            opt_f(row.mono_detected_onset_s),
            opt_f(row.mono_detected_offset_s),
            opt_f(row.mono_detected_hz),
            opt_f(row.mono_onset_err_ms),
            opt_f(row.mono_offset_err_ms),
            opt_f(row.mono_cents_err),
            row.multi_pitch_matched,
            opt_f(row.multi_detected_onset_s),
            opt_f(row.multi_detected_offset_s),
            opt_f(row.multi_detected_hz),
            sanitize_tsv_cell(&row.classification),
        ));
    }
    for u in &table.unmatched_detected_notes {
        lines.push(format!(
            "unmatched_detected\t{}:{}\tpitched\t{:.6}\t{:.6}\t{:.4}\tfalse\tfalse\t-\t-\t-\t-\t-\t-\tfalse\t-\t-\t-\t{}",
            sanitize_tsv_cell(&u.detector),
            u.detected_index,
            u.start_s,
            u.end_s,
            u.median_hz,
            sanitize_tsv_cell(&u.classification),
        ));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Independent RMS-envelope transient detector for unpitched percussion scoring.
fn detect_energy_onsets_s(samples: &[f32], rate: u32) -> Vec<f64> {
    if rate == 0 || rate > 384_000 {
        return Vec::new();
    }
    let hop = ((rate as usize) / 200).max(1); // 5 ms hop
    let win = hop * 2;
    let mut energies = Vec::new();
    let mut pos = 0usize;
    while pos + win <= samples.len() {
        let rms = (samples[pos..pos + win]
            .iter()
            .map(|&s| {
                let x = if s.is_finite() { f64::from(s) } else { 0.0 };
                x * x
            })
            .sum::<f64>()
            / win as f64)
            .sqrt();
        energies.push(rms);
        pos += hop;
    }
    let mut onsets = Vec::new();
    let min_gap_frames = 8; // 40 ms refractory
    let mut last_idx: Option<usize> = None;
    for i in 0..energies.len() {
        let prev = if i == 0 { 0.0 } else { energies[i - 1] };
        let curr = energies[i];
        if curr > 0.025 && curr > prev * 2.5 && last_idx.is_none_or(|l| i >= l + min_gap_frames) {
            onsets.push((i * hop) as f64 / f64::from(rate));
            last_idx = Some(i);
        }
    }
    onsets
}

pub(crate) fn score_unpitched_events(
    expected: &[&ExpectedEvent],
    dry: &[f32],
    rate: u32,
    criteria: &UnpitchedHitCriteria,
) -> (f64, f64) {
    let detected = detect_energy_onsets_s(dry, rate);
    let tol_s = criteria.onset_tolerance_ms / 1000.0;
    if !tol_s.is_finite() || tol_s < 0.0 {
        return (0.0, 0.0);
    }
    let mut active_expected = Vec::with_capacity(expected.len());
    let mut excluded_ghost_expected = Vec::new();
    for &exp in expected {
        if !criteria.include_ghost_notes_in_denominator
            && exp.kind.to_ascii_lowercase().contains("ghost")
        {
            excluded_ghost_expected.push(exp);
        } else {
            active_expected.push(exp);
        }
    }
    let mut used = vec![false; detected.len()];
    let mut matched = 0usize;
    for exp in &active_expected {
        let mut best: Option<(usize, f64)> = None;
        for (idx, &t) in detected.iter().enumerate() {
            if used[idx] {
                continue;
            }
            let err = (t - exp.onset_s).abs();
            if err <= tol_s && best.is_none_or(|(_, e)| err < e) {
                best = Some((idx, err));
            }
        }
        if let Some((idx, _)) = best {
            used[idx] = true;
            matched += 1;
        }
    }
    let mut ignored_ghost_detected = 0usize;
    for ghost in &excluded_ghost_expected {
        let mut best: Option<(usize, f64)> = None;
        for (idx, &t) in detected.iter().enumerate() {
            if used[idx] {
                continue;
            }
            let err = (t - ghost.onset_s).abs();
            if err <= tol_s && best.is_none_or(|(_, e)| err < e) {
                best = Some((idx, err));
            }
        }
        if let Some((idx, _)) = best {
            used[idx] = true;
            ignored_ghost_detected += 1;
        }
    }
    let effective_detected = detected.len().saturating_sub(ignored_ghost_detected);
    if active_expected.is_empty() && effective_detected == 0 {
        return (1.0, 1.0);
    }
    if active_expected.is_empty() {
        return (0.0, 1.0);
    }
    if effective_detected == 0 {
        return (1.0, 0.0);
    }
    (
        matched as f64 / effective_detected as f64,
        matched as f64 / active_expected.len() as f64,
    )
}
