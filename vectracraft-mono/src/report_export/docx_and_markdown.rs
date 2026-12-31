// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native OOXML DOCX, SMF marker, and Markdown report export spoke.
use super::*;

// ======================= NATIVE OOXML DOCX EXPORT VIA CRAFT-DOCX =======================

#[cfg(feature = "docx")]
fn docx_styled_para(
    text: &str,
    style: Option<&str>,
    size_pt: f32,
    bold: bool,
    rgb: Option<(u8, u8, u8)>,
    space_before: Option<f32>,
    space_after: Option<f32>,
) -> std::sync::Arc<craft_wordmodel::Block> {
    use craft_wordmodel::{para_block, CharProps, ParaProps, Paragraph, Rgb, TextColor};
    let char_props = CharProps {
        size: Some(size_pt),
        bold: if bold { Some(true) } else { None },
        color: rgb.map(|(r, g, b)| TextColor::Rgb(Rgb(r, g, b))),
        ..Default::default()
    };
    let mut p = Paragraph::with_text(text, char_props);
    p.props = ParaProps {
        style: style.map(str::to_string),
        space_before,
        space_after,
        ..Default::default()
    };
    para_block(p)
}

#[cfg(feature = "docx")]
fn docx_table_cell(
    text: &str,
    width_pt: f32,
    bold: bool,
    size_pt: f32,
    fg: Option<(u8, u8, u8)>,
    bg: Option<(u8, u8, u8)>,
) -> craft_wordmodel::Cell {
    use craft_wordmodel::props::CellProps;
    use craft_wordmodel::{para_block, Cell, CharProps, ParaProps, Paragraph, Rgb, TextColor};
    let char_props = CharProps {
        size: Some(size_pt),
        bold: if bold { Some(true) } else { None },
        color: fg.map(|(r, g, b)| TextColor::Rgb(Rgb(r, g, b))),
        ..Default::default()
    };
    let mut p = Paragraph::with_text(text, char_props);
    p.props = ParaProps {
        space_before: Some(1.5),
        space_after: Some(1.5),
        ..Default::default()
    };
    Cell {
        props: CellProps {
            width: Some(width_pt),
            span: 1,
            shading: bg.map(|(r, g, b)| Rgb(r, g, b)),
            margins: Some([3.0, 5.0, 3.0, 5.0]),
            ..Default::default()
        },
        blocks: vec![para_block(p)],
        ..Default::default()
    }
}

/// Export a native OOXML Word `.docx` technical white paper using pinned `craft-wordmodel`
/// and `craft-docx`, written atomically via `atomic_write_bytes`.
#[cfg(feature = "docx")]
pub fn export_report_docx_craft(
    report: &TechnicalReport,
    out_path: &Path,
) -> Result<ExportReceipt> {
    use craft_wordmodel::props::TableProps;
    use craft_wordmodel::{Block, CoreProps, Document, Row, Table};
    use std::sync::Arc;

    craft_docx::set_application_name("VectraCraft");

    let mut doc = Document::new();
    doc.core = CoreProps {
        title: format!("VectraCraft Technical Report - {}", report.title),
        subject: format!("Pipeline: {}", report.pipeline_label),
        creator: "VectraCraft Audio Workstation".into(),
        description:
            "Blind Before-and-After Technical Report (Measured & Inferred) exported via craft-docx"
                .into(),
        category: "Audio Technical Report".into(),
        revision: 1,
        ..Default::default()
    };

    let hdr_bg = Some((24, 34, 52));
    let hdr_fg = Some((236, 242, 250));
    let alt_bg = Some((244, 247, 252));
    let mut body: Vec<Arc<Block>> = Vec::with_capacity(24);

    body.push(docx_styled_para(
        "VECTRACRAFT TECHNICAL REPORT",
        Some("Title"),
        18.0,
        true,
        Some((22, 48, 86)),
        Some(0.0),
        Some(4.0),
    ));
    body.push(docx_styled_para(
        &format!(
            "{}  |  Pipeline: {}  |  {:.1} kHz mono  |  {:.2} s",
            report.title,
            report.pipeline_label,
            f64::from(report.before.sample_rate) / 1000.0,
            safe_f64(report.before.duration_s, 0.0).max(0.0)
        ),
        None,
        10.0,
        false,
        Some((74, 88, 110)),
        Some(0.0),
        Some(4.0),
    ));
    body.push(docx_styled_para(
        "BLIND PROTOCOL: Before analyzes raw input only | After analyzes final export only | Comparison lists significant numeric deltas only",
        None,
        9.0,
        true,
        Some((18, 112, 92)),
        Some(0.0),
        Some(10.0),
    ));

    // Section 1: Comparison Summary Table
    body.push(docx_styled_para(
        "1. Comparison Summary (Significant Numeric Deltas)",
        Some("Heading1"),
        13.0,
        true,
        Some((22, 62, 112)),
        Some(8.0),
        Some(4.0),
    ));
    let mut comp_rows = Vec::with_capacity(report.comparison.deltas.len() + 1);
    comp_rows.push(Row {
        cells: vec![
            docx_table_cell("Metric", 160.0, true, 9.5, hdr_fg, hdr_bg),
            docx_table_cell(
                "Significant Blind Delta Summary",
                308.0,
                true,
                9.5,
                hdr_fg,
                hdr_bg,
            ),
        ],
        ..Default::default()
    });
    for (idx, d) in report.comparison.deltas.iter().enumerate() {
        let row_bg = if idx % 2 == 1 { alt_bg } else { None };
        comp_rows.push(Row {
            cells: vec![
                docx_table_cell(&d.metric, 160.0, true, 9.0, None, row_bg),
                docx_table_cell(&d.summary, 308.0, false, 9.0, None, row_bg),
            ],
            ..Default::default()
        });
    }
    body.push(Arc::new(Block::Table(Table {
        props: TableProps {
            width: Some(468.0),
            fixed: true,
            caption: Some("Significant Blind Numeric Deltas".into()),
            ..Default::default()
        },
        grid: vec![160.0, 308.0],
        rows: comp_rows,
        ..Default::default()
    })));

    // Sections 2 & 3: Blind Before & After Findings Tables
    for (heading, findings, caption) in [
        (
            "2. Before Analysis (Blind - Raw Input Only)",
            &report.before.findings,
            "Blind Before Findings",
        ),
        (
            "3. After Analysis (Blind - Final Export Only)",
            &report.after.findings,
            "Blind After Findings",
        ),
    ] {
        body.push(docx_styled_para(
            heading,
            Some("Heading1"),
            13.0,
            true,
            Some((22, 62, 112)),
            Some(12.0),
            Some(4.0),
        ));
        let mut rows = Vec::with_capacity(findings.len() + 1);
        rows.push(Row {
            cells: vec![
                docx_table_cell("Tag", 78.0, true, 9.5, hdr_fg, hdr_bg),
                docx_table_cell("Category", 130.0, true, 9.5, hdr_fg, hdr_bg),
                docx_table_cell("Value & Detail", 260.0, true, 9.5, hdr_fg, hdr_bg),
            ],
            ..Default::default()
        });
        for (idx, f) in findings.iter().enumerate() {
            let row_bg = if idx % 2 == 1 { alt_bg } else { None };
            let tag_fg = if f.tag == EvidenceTag::Measured {
                Some((18, 96, 148))
            } else {
                Some((156, 98, 14))
            };
            rows.push(Row {
                cells: vec![
                    docx_table_cell(
                        &format!("[{}]", f.tag.label().to_uppercase()),
                        78.0,
                        true,
                        8.5,
                        tag_fg,
                        row_bg,
                    ),
                    docx_table_cell(&f.category, 130.0, true, 9.0, None, row_bg),
                    docx_table_cell(&f.value, 260.0, false, 9.0, None, row_bg),
                ],
                ..Default::default()
            });
        }
        body.push(Arc::new(Block::Table(Table {
            props: TableProps {
                width: Some(468.0),
                fixed: true,
                caption: Some(caption.into()),
                ..Default::default()
            },
            grid: vec![78.0, 130.0, 260.0],
            rows,
            ..Default::default()
        })));
    }

    // Section 4: Audio Buffer Plot Summary & 1/3-Octave Spectrum Table
    body.push(docx_styled_para(
        "4. Audio Buffer Plot Summary & 1/3-Octave Spectrum (dBFS)",
        Some("Heading1"),
        13.0,
        true,
        Some((22, 62, 112)),
        Some(12.0),
        Some(4.0),
    ));
    let safe_wf_scale = safe_f32(report.plots.waveform_scale_linear, 1.0).max(1e-4);
    let safe_max_hz = safe_f32(report.plots.max_hz, 20_000.0).max(20.0);
    let (safe_db_lo, safe_db_hi) = ordered_db_range(report.plots.spectrogram_db_range);
    let safe_diff_hi = safe_f32(report.plots.diff_db_range[1], 24.0).abs().max(1.0);
    body.push(docx_styled_para(
        &format!(
            "Waveform Overview: {} bins per channel, shared linear scale +/-{:.4} | Spectrogram Grid: {} x {} (20 Hz - {:.0} Hz, {:.0} to {:.0} dBFS, diff +/-{:.0} dB).",
            report.plots.waveform_bins,
            safe_wf_scale,
            report.plots.spectrogram_cols.min(MAX_SPECTROGRAM_DIM),
            report.plots.spectrogram_rows.min(MAX_SPECTROGRAM_DIM),
            safe_max_hz,
            safe_db_lo,
            safe_db_hi,
            safe_diff_hi
        ),
        None,
        9.5,
        false,
        Some((60, 72, 92)),
        Some(0.0),
        Some(6.0),
    ));

    let band_count = report.plots.third_octave.centers_hz.len();
    let mut spec_rows = Vec::with_capacity(band_count + 1);
    spec_rows.push(Row {
        cells: vec![
            docx_table_cell("Band (Hz)", 117.0, true, 9.0, hdr_fg, hdr_bg),
            docx_table_cell("Before (dBFS)", 117.0, true, 9.0, hdr_fg, hdr_bg),
            docx_table_cell("After (dBFS)", 117.0, true, 9.0, hdr_fg, hdr_bg),
            docx_table_cell("Delta (dB)", 117.0, true, 9.0, hdr_fg, hdr_bg),
        ],
        ..Default::default()
    });
    for i in 0..band_count {
        let row_bg = if i % 2 == 1 { alt_bg } else { None };
        let hz = safe_f32(report.plots.third_octave.centers_hz[i], 0.0).max(0.0);
        let b_db = safe_f32(
            report
                .plots
                .third_octave
                .before_db
                .get(i)
                .copied()
                .unwrap_or(-96.0),
            -96.0,
        );
        let a_db = safe_f32(
            report
                .plots
                .third_octave
                .after_db
                .get(i)
                .copied()
                .unwrap_or(-96.0),
            -96.0,
        );
        let d_db = safe_f32(
            report
                .plots
                .third_octave
                .delta_db
                .get(i)
                .copied()
                .unwrap_or(0.0),
            0.0,
        );
        spec_rows.push(Row {
            cells: vec![
                docx_table_cell(&format!("{hz:.1}"), 117.0, true, 8.5, None, row_bg),
                docx_table_cell(&format!("{b_db:.2}"), 117.0, false, 8.5, None, row_bg),
                docx_table_cell(&format!("{a_db:.2}"), 117.0, false, 8.5, None, row_bg),
                docx_table_cell(&format!("{d_db:+.2}"), 117.0, false, 8.5, None, row_bg),
            ],
            ..Default::default()
        });
    }
    body.push(Arc::new(Block::Table(Table {
        props: TableProps {
            width: Some(468.0),
            fixed: true,
            caption: Some("ISO 1/3-Octave Spectrum Comparison".into()),
            ..Default::default()
        },
        grid: vec![117.0, 117.0, 117.0, 117.0],
        rows: spec_rows,
        ..Default::default()
    })));

    body.push(docx_styled_para(
        &format!(
            "Generated by VectraCraft via craft-docx + craft-wordmodel ({CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT}) | Atomic write via craft-atomic | Native desktop runs in apps/vectracraft-native."
        ),
        None,
        8.5,
        false,
        Some((100, 112, 130)),
        Some(10.0),
        Some(0.0),
    ));

    doc.body = body;

    let docx_bytes =
        craft_docx::write(&doc).map_err(|err| format!("craft-docx write failed: {err}"))?;
    atomic_write_bytes(out_path, &docx_bytes)?;

    Ok(ExportReceipt {
        requested_format: "docx".into(),
        actual_format: "docx".into(),
        extension: "docx".into(),
        content_type:
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document".into(),
        engine: format!(
            "craft-docx + craft-wordmodel (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} via report_export.rs)"
        ),
        fallback_used: false,
        fallback_note: None,
        bytes: docx_bytes.len(),
        sha256: digest::sha256(&docx_bytes),
    })
}

/// Read back the document title and body block count from an OOXML `.docx` byte buffer via
/// `craft_docx::read` (isolated here for verification tests).
#[cfg(feature = "docx")]
pub fn inspect_docx_package_summary(bytes: &[u8]) -> Result<(String, usize)> {
    let doc = craft_docx::read(bytes).map_err(|err| format!("craft-docx read failed: {err}"))?;
    Ok((doc.core.title, doc.body.len()))
}

// ======================= STANDARD MIDI FILE (SMF) CUES VIA CRAFT-MIDI =======================

/// Portable cue/marker specification converted into a 960-PPQ Standard MIDI File (`craft-midi`).
#[derive(Clone, Debug)]
pub struct SmfCueSpec {
    pub name: String,
    pub start_s: f64,
    pub duration_s: f64,
    pub midi_note: Option<u8>,
    pub velocity: u8,
}

/// Encode session cues/markers into a Format-1 Standard MIDI File (`MThd`, 960 PPQ at 120 BPM,
/// where 1.0 s = 1,920 ticks) using pinned `craft-midi` behind `report_export.rs`.
pub fn encode_session_markers_smf_craft(
    session_title: &str,
    cues: &[SmfCueSpec],
) -> Result<Vec<u8>> {
    use craft_midi::{write_smf, Note, Sequence, Smf, SmfTrack, PPQ};

    // At 120 BPM (0.5 s per quarter note), ticks_per_second = 2 * PPQ = 1920.0.
    let ticks_per_sec = f64::from(PPQ) * 2.0;
    let sec_to_ticks = |sec: f64| -> i64 {
        if !sec.is_finite() || sec <= 0.0 {
            0
        } else {
            (sec.min(86_400.0 * 10.0) * ticks_per_sec).round() as i64
        }
    };

    let mut markers = Vec::with_capacity(cues.len());
    let mut seq = Sequence::default();
    for cue in cues {
        let start_tick = sec_to_ticks(cue.start_s);
        let clean_label: String = cue
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        if !clean_label.trim().is_empty() {
            markers.push((start_tick, clean_label));
        }
        if let Some(pitch) = cue.midi_note {
            let len_ticks = sec_to_ticks(cue.duration_s).max(i64::from(PPQ) / 8);
            seq.notes.push(Note {
                pitch: pitch.min(127),
                velocity: cue.velocity.clamp(1, 127),
                release_velocity: 64,
                channel: 0,
                start: start_tick,
                length: len_ticks,
            });
        }
    }
    seq.sort();

    let clean_track_name: String = format!("{session_title} - Cue Guide")
        .chars()
        .filter(|c| !c.is_control())
        .take(96)
        .collect();

    let smf = Smf {
        format: 1,
        tracks: vec![SmfTrack {
            name: clean_track_name,
            sequence: seq,
        }],
        tempos: vec![(0, 120.0)],
        meters: vec![(0, 4, 4)],
        markers,
        key_sigs: Vec::new(),
    };

    write_smf(&smf).map_err(|err| format!("craft-midi write_smf failed: {err}").into())
}

/// Parse back marker count and note count from a Standard MIDI File buffer via `craft_midi::read_smf`.
pub fn inspect_smf_summary(bytes: &[u8]) -> Result<(usize, usize)> {
    let smf =
        craft_midi::read_smf(bytes).map_err(|err| format!("craft-midi read_smf failed: {err}"))?;
    let note_count: usize = smf.tracks.iter().map(|t| t.sequence.notes.len()).sum();
    Ok((smf.markers.len(), note_count))
}

/// Export readable Markdown white paper (including embedded numeric plot summaries),
/// also serving as the documented fallback when `craft-docx` is compiled out (`--no-default-features`).
pub fn export_report_markdown(
    report: &TechnicalReport,
    out_path: &Path,
    requested_format: &str,
) -> Result<ExportReceipt> {
    let is_docx_fallback = requested_format.eq_ignore_ascii_case("docx");
    let mut doc = String::with_capacity(report.whitepaper_markdown.len() + 2048);
    if is_docx_fallback {
        doc.push_str(
            "> **Fallback Notice**: `craft-docx` from `storytold/craft-libs` is disabled in this minimal `--no-default-features` build (see `CRAFT_LIBS_MAINTENANCE.md`). Exported readable Markdown technical report instead; dark-mode PDF with embedded plots is available via pinned `craft-pdf`.\n\n",
        );
    }
    doc.push_str(&report.whitepaper_markdown);
    doc.push_str("\n## 5. Embedded Plot Data Summary (Derived From Audio Buffers)\n\n");
    let safe_wf_scale = safe_f32(report.plots.waveform_scale_linear, 1.0).max(1e-4);
    let safe_max_hz = safe_f32(report.plots.max_hz, 20_000.0).max(20.0);
    let (safe_db_lo, safe_db_hi) = ordered_db_range(report.plots.spectrogram_db_range);
    let safe_diff_hi = safe_f32(report.plots.diff_db_range[1], 24.0).abs().max(1.0);
    let _ = writeln!(
        doc,
        "- **Waveform Overview**: {} bins per channel, shared linear scale `±{:.4}`.",
        report.plots.waveform_bins, safe_wf_scale
    );
    let _ = writeln!(
        doc,
        "- **Spectrograms (Original, Final, Difference)**: `{} × {}` log-frequency grid (`20 Hz` – `{:.0} Hz`, shared scale `{:.0}` to `{:.0} dBFS`, diff `±{:.0} dB`).",
        report.plots.spectrogram_cols.min(MAX_SPECTROGRAM_DIM),
        report.plots.spectrogram_rows.min(MAX_SPECTROGRAM_DIM),
        safe_max_hz,
        safe_db_lo,
        safe_db_hi,
        safe_diff_hi
    );
    doc.push_str("\n### 1/3-Octave Spectrum Table (dBFS)\n\n| Band (Hz) | Before (dBFS) | After (dBFS) | Delta (dB) |\n| --- | --- | --- | --- |\n");
    for i in 0..report.plots.third_octave.centers_hz.len() {
        let hz = safe_f32(report.plots.third_octave.centers_hz[i], 0.0).max(0.0);
        let b_db = safe_f32(
            report
                .plots
                .third_octave
                .before_db
                .get(i)
                .copied()
                .unwrap_or(-96.0),
            -96.0,
        );
        let a_db = safe_f32(
            report
                .plots
                .third_octave
                .after_db
                .get(i)
                .copied()
                .unwrap_or(-96.0),
            -96.0,
        );
        let d_db = safe_f32(
            report
                .plots
                .third_octave
                .delta_db
                .get(i)
                .copied()
                .unwrap_or(0.0),
            0.0,
        );
        let _ = writeln!(doc, "| {hz:.1} | {b_db:.2} | {a_db:.2} | {d_db:+.2} |");
    }

    let bytes = doc.as_bytes();
    atomic_write_bytes(out_path, bytes)?;

    Ok(ExportReceipt {
        requested_format: requested_format.to_ascii_lowercase(),
        actual_format: "markdown".into(),
        extension: "md".into(),
        content_type: "text/markdown; charset=utf-8".into(),
        engine: if is_docx_fallback {
            "markdown fallback (craft-docx feature disabled; isolated in report_export.rs)".into()
        } else {
            format!(
                "VectraCraft Markdown white-paper exporter + craft-atomic ({CRAFT_LIBS_PIN_SHORT})"
            )
        },
        fallback_used: is_docx_fallback,
        fallback_note: if is_docx_fallback {
            Some(
                "craft-docx feature is disabled in this minimal build; exported readable Markdown report instead (enable default `docx` feature for native OOXML .docx export)."
                    .into(),
            )
        } else {
            None
        },
        bytes: bytes.len(),
        sha256: digest::sha256(bytes),
    })
}

pub fn export_report(
    report: &TechnicalReport,
    out_path: &Path,
    format: &str,
) -> Result<ExportReceipt> {
    match format.to_ascii_lowercase().as_str() {
        "pdf" => export_report_pdf_craft(report, out_path),
        "md" | "markdown" => export_report_markdown(report, out_path, "markdown"),
        #[cfg(feature = "docx")]
        "docx" => export_report_docx_craft(report, out_path),
        #[cfg(not(feature = "docx"))]
        "docx" => export_report_markdown(report, out_path, "docx"),
        other => Err(format!(
            "Unsupported report export format '{other}'; use pdf, markdown, or docx"
        )
        .into()),
    }
}
