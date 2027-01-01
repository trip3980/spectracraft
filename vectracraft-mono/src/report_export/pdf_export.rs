// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Dark-mode technical report PDF 1.7 exporter backed by pinned `craft-pdf`.
use super::{
    atomic_write_bytes, ordered_db_range, safe_f64, CRAFT_LIBS_PIN_KIND, CRAFT_LIBS_PIN_SHORT,
    MAX_SPECTROGRAM_DIM,
};
use crate::technical_report::{EvidenceTag, ExportReceipt, TechnicalReport};
use crate::{digest, Result};
use std::fmt::Write as _;
use std::path::Path;

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let ascii = match ch {
            '—' | '–' => '-',
            '−' => '-',
            '·' => '|',
            '×' => 'x',
            '±' => '+',
            '→' => '>',
            c if c.is_ascii() && (c as u32) >= 32 && (c as u32) <= 126 => c,
            _ => ' ',
        };
        match ascii {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c => out.push(c),
        }
    }
    out
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(3)).collect();
        t.push_str("...");
        t
    }
}

pub(super) fn magma_rgb(u: f32) -> [u8; 3] {
    let u = if u.is_finite() {
        u.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (r, g, b) = if u < 0.25 {
        let t = u / 0.25;
        (14.0 + 38.0 * t, 17.0 + 20.0 * t, 28.0 + 96.0 * t)
    } else if u < 0.55 {
        let t = (u - 0.25) / 0.30;
        (52.0 + 138.0 * t, 37.0 + 32.0 * t, 124.0 + 44.0 * t)
    } else if u < 0.82 {
        let t = (u - 0.55) / 0.27;
        (190.0 + 60.0 * t, 69.0 + 125.0 * t, 168.0 - 110.0 * t)
    } else {
        let t = (u - 0.82) / 0.18;
        (250.0 + 5.0 * t, 194.0 + 58.0 * t, 58.0 + 180.0 * t)
    };
    [r as u8, g as u8, b as u8]
}

pub(super) fn diverging_diff_rgb(diff_db: f32, max_abs: f32) -> [u8; 3] {
    if !diff_db.is_finite() {
        return [24, 28, 36];
    }
    let denom = if max_abs.is_finite() {
        max_abs.max(1.0)
    } else {
        1.0
    };
    let u = (diff_db / denom).clamp(-1.0, 1.0);
    if u >= 0.0 {
        let r = 24.0 + 230.0 * u;
        let g = 28.0 + 152.0 * u;
        let b = 36.0 + 14.0 * u;
        [r as u8, g as u8, b as u8]
    } else {
        let t = -u;
        let r = 24.0 + 18.0 * t;
        let g = 28.0 + 178.0 * t;
        let b = 36.0 + 214.0 * t;
        [r as u8, g as u8, b as u8]
    }
}

fn spectrogram_to_rgb_bytes(grid: &[f32], cols: usize, rows: usize, db_range: [f32; 2]) -> Vec<u8> {
    let cols = cols.min(MAX_SPECTROGRAM_DIM);
    let rows = rows.min(MAX_SPECTROGRAM_DIM);
    let Some(byte_cap) = cols.checked_mul(rows).and_then(|n| n.checked_mul(3)) else {
        return Vec::new();
    };
    let mut rgb = Vec::with_capacity(byte_cap);
    let (lo, hi) = ordered_db_range(db_range);
    let span = (hi - lo).max(1.0);
    for row in (0..rows).rev() {
        for col in 0..cols {
            let db = row
                .checked_mul(cols)
                .and_then(|offset| offset.checked_add(col))
                .and_then(|idx| grid.get(idx))
                .copied()
                .unwrap_or(lo);
            let u = if db.is_finite() {
                (db - lo) / span
            } else {
                0.0
            };
            rgb.extend_from_slice(&magma_rgb(u));
        }
    }
    rgb
}

fn diff_spectrogram_to_rgb_bytes(grid: &[f32], cols: usize, rows: usize, max_abs: f32) -> Vec<u8> {
    let cols = cols.min(MAX_SPECTROGRAM_DIM);
    let rows = rows.min(MAX_SPECTROGRAM_DIM);
    let Some(byte_cap) = cols.checked_mul(rows).and_then(|n| n.checked_mul(3)) else {
        return Vec::new();
    };
    let mut rgb = Vec::with_capacity(byte_cap);
    for row in (0..rows).rev() {
        for col in 0..cols {
            let d = row
                .checked_mul(cols)
                .and_then(|offset| offset.checked_add(col))
                .and_then(|idx| grid.get(idx))
                .copied()
                .unwrap_or(0.0);
            rgb.extend_from_slice(&diverging_diff_rgb(d, max_abs));
        }
    }
    rgb
}

fn pdf_text(
    stream: &mut String,
    font: &str,
    size: f64,
    rgb: (f64, f64, f64),
    x: f64,
    y: f64,
    text: &str,
) {
    let _ = writeln!(
        stream,
        "BT /{font} {size:.1} Tf {:.3} {:.3} {:.3} rg 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET",
        rgb.0,
        rgb.1,
        rgb.2,
        pdf_escape(text)
    );
}

fn pdf_rect_fill(stream: &mut String, rgb: (f64, f64, f64), x: f64, y: f64, w: f64, h: f64) {
    let _ = writeln!(
        stream,
        "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f",
        rgb.0, rgb.1, rgb.2
    );
}

fn pdf_rect_stroke(stream: &mut String, rgb: (f64, f64, f64), x: f64, y: f64, w: f64, h: f64) {
    let _ = writeln!(
        stream,
        "0.6 w {:.3} {:.3} {:.3} RG {x:.2} {y:.2} {w:.2} {h:.2} re S",
        rgb.0, rgb.1, rgb.2
    );
}

/// Export a dark-mode-styled PDF 1.7 white paper with embedded plots using pinned `craft-pdf`
/// and `atomic_write_bytes`.
pub fn export_report_pdf_craft(report: &TechnicalReport, out_path: &Path) -> Result<ExportReceipt> {
    let page_w = 612.0_f64;
    let page_h = 792.0_f64;
    let bg = (0.071, 0.078, 0.098);
    let card = (0.106, 0.118, 0.145);
    let border = (0.215, 0.243, 0.298);
    let fg = (0.910, 0.929, 0.961);
    let muted = (0.610, 0.655, 0.725);
    let cyan = (0.310, 0.780, 0.940);
    let amber = (0.950, 0.700, 0.280);
    let emerald = (0.298, 0.776, 0.675);

    // ===== PAGE 1: Dark-Mode White-Paper Text, Blind Before/After Tables & Comparison =====
    let mut p1 = String::with_capacity(16_384);
    pdf_rect_fill(&mut p1, bg, 0.0, 0.0, page_w, page_h);
    pdf_rect_fill(
        &mut p1,
        (0.095, 0.115, 0.155),
        0.0,
        page_h - 68.0,
        page_w,
        68.0,
    );
    pdf_rect_fill(&mut p1, cyan, 0.0, page_h - 70.0, page_w, 2.0);

    pdf_text(
        &mut p1,
        "F2",
        16.0,
        fg,
        36.0,
        page_h - 32.0,
        "VECTRACRAFT TECHNICAL REPORT",
    );
    let safe_duration_s = safe_f64(report.before.duration_s, 0.0).clamp(0.0, 1.0e9);
    pdf_text(
        &mut p1,
        "F1",
        9.5,
        muted,
        36.0,
        page_h - 49.0,
        &truncate_chars(
            &format!(
                "{}  |  Pipeline: {}  |  {:.1} kHz mono  |  {:.2} s",
                report.title,
                report.pipeline_label,
                f64::from(report.before.sample_rate) / 1000.0,
                safe_duration_s
            ),
            98,
        ),
    );
    pdf_text(
        &mut p1,
        "F3",
        7.5,
        emerald,
        36.0,
        page_h - 62.0,
        "BLIND PROTOCOL: Before analyzes raw input only | After analyzes final export only | Comparison lists significant numeric deltas only",
    );

    // Section 1: Comparison Summary
    let mut y = page_h - 90.0;
    pdf_text(
        &mut p1,
        "F2",
        11.0,
        cyan,
        36.0,
        y,
        "1. COMPARISON SUMMARY (SIGNIFICANT NUMERIC DELTAS)",
    );
    y -= 10.0;
    let delta_rows = report.comparison.deltas.len().min(9);
    let comp_h = 18.0 + delta_rows as f64 * 14.5;
    pdf_rect_fill(&mut p1, card, 36.0, y - comp_h, page_w - 72.0, comp_h);
    pdf_rect_stroke(&mut p1, border, 36.0, y - comp_h, page_w - 72.0, comp_h);
    let mut cy = y - 14.0;
    for d in report.comparison.deltas.iter().take(delta_rows) {
        pdf_text(
            &mut p1,
            "F2",
            8.0,
            fg,
            44.0,
            cy,
            &truncate_chars(&d.metric, 26),
        );
        pdf_text(
            &mut p1,
            "F3",
            7.8,
            emerald,
            185.0,
            cy,
            &truncate_chars(&d.summary, 76),
        );
        cy -= 14.5;
    }

    // Sections 2 & 3: Before (Blind) & After (Blind) Findings Cards
    let mut draw_findings_card = |heading: &str,
                                  findings: &[crate::technical_report::ReportFinding],
                                  max_rows: usize,
                                  top_y: f64|
     -> f64 {
        pdf_text(&mut p1, "F2", 11.0, cyan, 36.0, top_y, heading);
        let box_top = top_y - 10.0;
        let rows = findings.len().min(max_rows);
        let h = 16.0 + rows as f64 * 16.5;
        pdf_rect_fill(&mut p1, card, 36.0, box_top - h, page_w - 72.0, h);
        pdf_rect_stroke(&mut p1, border, 36.0, box_top - h, page_w - 72.0, h);
        let mut row_y = box_top - 14.0;
        for f in findings.iter().take(rows) {
            let tag_rgb = if f.tag == EvidenceTag::Measured {
                cyan
            } else {
                amber
            };
            pdf_text(
                &mut p1,
                "F3",
                7.2,
                tag_rgb,
                44.0,
                row_y,
                &format!("[{}]", f.tag.label().to_uppercase()),
            );
            pdf_text(
                &mut p1,
                "F2",
                8.0,
                fg,
                108.0,
                row_y,
                &truncate_chars(&f.category, 22),
            );
            pdf_text(
                &mut p1,
                "F1",
                7.8,
                fg,
                224.0,
                row_y,
                &truncate_chars(&f.value, 66),
            );
            row_y -= 16.5;
        }
        box_top - h
    };
    let after_b = draw_findings_card(
        "2. BEFORE ANALYSIS (BLIND - RAW INPUT ONLY)",
        &report.before.findings,
        10,
        y - comp_h - 18.0,
    );
    let _ = draw_findings_card(
        "3. AFTER ANALYSIS (BLIND - FINAL EXPORT ONLY)",
        &report.after.findings,
        9,
        after_b - 18.0,
    );

    pdf_text(
        &mut p1,
        "F3",
        7.2,
        muted,
        36.0,
        24.0,
        &format!(
            "Generated by VectraCraft via craft-pdf ({CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT}) | Page 1 of 2 - Measured & Inferred Technical White Paper"
        ),
    );

    // ===== PAGE 2: Embedded High-Contrast Audio Plots =====
    let mut p2 = String::with_capacity(32_768);
    pdf_rect_fill(&mut p2, bg, 0.0, 0.0, page_w, page_h);
    pdf_rect_fill(
        &mut p2,
        (0.095, 0.115, 0.155),
        0.0,
        page_h - 48.0,
        page_w,
        48.0,
    );
    pdf_rect_fill(&mut p2, cyan, 0.0, page_h - 50.0, page_w, 2.0);
    pdf_text(
        &mut p2,
        "F2",
        13.0,
        fg,
        36.0,
        page_h - 30.0,
        "AUDIO BUFFER DIAGNOSTIC PLOTS (SHARED SCALES)",
    );
    let safe_wf_scale = if report.plots.waveform_scale_linear.is_finite() {
        report.plots.waveform_scale_linear.clamp(1e-4, 1.0e6)
    } else {
        1.0
    };
    let safe_max_hz = if report.plots.max_hz.is_finite() {
        report.plots.max_hz.clamp(20.0, 1.0e6)
    } else {
        20_000.0
    };
    let (safe_db_lo, safe_db_hi) = ordered_db_range(report.plots.spectrogram_db_range);
    let safe_diff_hi = if report.plots.diff_db_range[1].is_finite() {
        report.plots.diff_db_range[1].abs().clamp(1.0, 240.0)
    } else {
        24.0
    };
    pdf_text(
        &mut p2,
        "F3",
        7.8,
        muted,
        36.0,
        page_h - 42.0,
        &format!(
            "Waveform scale: +/-{safe_wf_scale:.3} linear | Spectrogram: 20 Hz - {safe_max_hz:.0} Hz ({safe_db_lo:.0} to {safe_db_hi:.0} dBFS) | Diff: +/-{safe_diff_hi:.0} dB",
        ),
    );

    let plot_x = 40.0;
    let plot_w = page_w - 80.0;
    let wf_y = page_h - 150.0;
    let wf_h = 76.0;
    pdf_text(
        &mut p2,
        "F2",
        9.0,
        cyan,
        plot_x,
        wf_y + wf_h + 6.0,
        "A. WAVEFORM OVERVIEW (ORIGINAL [CYAN] VS FINAL [EMERALD], SAME LINEAR SCALE)",
    );
    pdf_rect_fill(&mut p2, card, plot_x, wf_y, plot_w, wf_h);
    pdf_rect_stroke(&mut p2, border, plot_x, wf_y, plot_w, wf_h);
    let draw_wf = |stream: &mut String,
                   bins: &[[f32; 2]],
                   scale: f32,
                   rgb: (f64, f64, f64),
                   y0: f64,
                   h: f64| {
        if bins.is_empty() {
            return;
        }
        let mid = y0 + h * 0.5;
        let half = h * 0.44;
        let denom = if scale.is_finite() {
            f64::from(scale.max(1e-4))
        } else {
            1.0
        };
        let inv = 1.0 / denom;
        let _ = writeln!(stream, "0.75 w {:.3} {:.3} {:.3} RG", rgb.0, rgb.1, rgb.2);
        for (i, &[lo, hi]) in bins.iter().enumerate() {
            let x = plot_x + (i as f64 + 0.5) * plot_w / bins.len() as f64;
            let lo_norm = if lo.is_finite() {
                (f64::from(lo) * inv).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let hi_norm = if hi.is_finite() {
                (f64::from(hi) * inv).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let y_lo = mid + lo_norm * half;
            let y_hi = mid + hi_norm * half;
            let _ = writeln!(stream, "{x:.2} {y_lo:.2} m {x:.2} {y_hi:.2} l S");
        }
    };
    draw_wf(
        &mut p2,
        &report.plots.waveform_before,
        report.plots.waveform_scale_linear,
        cyan,
        wf_y + wf_h * 0.5,
        wf_h * 0.5,
    );
    draw_wf(
        &mut p2,
        &report.plots.waveform_after,
        report.plots.waveform_scale_linear,
        emerald,
        wf_y,
        wf_h * 0.5,
    );

    let sp_h = 84.0;
    let mut sp_y = wf_y;
    for (title, xobj) in [
        (
            "B. SPECTROGRAM - ORIGINAL INPUT (LOG 20 HZ - 20 KHZ, -96 TO 0 DBFS)",
            "Im1",
        ),
        (
            "C. SPECTROGRAM - FINAL EXPORT (IDENTICAL LOG SCALE & DBFS FLOOR)",
            "Im2",
        ),
        (
            "D. DIFFERENCE SPECTROGRAM (FINAL - ORIGINAL: AMBER = BOOST, CYAN = CUT)",
            "Im3",
        ),
    ] {
        sp_y -= sp_h + 24.0;
        pdf_text(&mut p2, "F2", 9.0, cyan, plot_x, sp_y + sp_h + 6.0, title);
        pdf_rect_stroke(&mut p2, border, plot_x, sp_y, plot_w, sp_h);
        let _ = writeln!(
            p2,
            "q {plot_w:.2} 0 0 {sp_h:.2} {plot_x:.2} {sp_y:.2} cm /{xobj} Do Q"
        );
    }
    let sp3_y = sp_y;

    let bot_h = 112.0;
    let bot_y = sp3_y - bot_h - 26.0;
    let half_w = (plot_w - 16.0) * 0.5;
    pdf_text(
        &mut p2,
        "F2",
        8.5,
        cyan,
        plot_x,
        bot_y + bot_h + 6.0,
        "E. 1/3-OCTAVE SPECTRUM (25 HZ - 12.5 KHZ)",
    );
    pdf_rect_fill(&mut p2, card, plot_x, bot_y, half_w, bot_h);
    pdf_rect_stroke(&mut p2, border, plot_x, bot_y, half_w, bot_h);
    let nb = report.plots.third_octave.centers_hz.len().max(1);
    let bar_slot = (half_w - 12.0) / nb as f64;
    for i in 0..nb {
        let bx = plot_x + 6.0 + i as f64 * bar_slot;
        let b_db = report
            .plots
            .third_octave
            .before_db
            .get(i)
            .copied()
            .unwrap_or(-96.0);
        let a_db = report
            .plots
            .third_octave
            .after_db
            .get(i)
            .copied()
            .unwrap_or(-96.0);
        let ub = if b_db.is_finite() {
            f64::from(((b_db + 96.0) / 96.0).clamp(0.0, 1.0))
        } else {
            0.0
        };
        let ua = if a_db.is_finite() {
            f64::from(((a_db + 96.0) / 96.0).clamp(0.0, 1.0))
        } else {
            0.0
        };
        pdf_rect_fill(
            &mut p2,
            (0.28, 0.52, 0.78),
            bx,
            bot_y + 12.0,
            bar_slot * 0.42,
            ub * (bot_h - 20.0),
        );
        pdf_rect_fill(
            &mut p2,
            emerald,
            bx + bar_slot * 0.44,
            bot_y + 12.0,
            bar_slot * 0.42,
            ua * (bot_h - 20.0),
        );
    }
    pdf_text(
        &mut p2,
        "F3",
        6.5,
        muted,
        plot_x + 6.0,
        bot_y + 3.0,
        "25Hz    100Hz   200Hz    1kHz     4kHz    12.5kHz",
    );

    let rx = plot_x + half_w + 16.0;
    pdf_text(
        &mut p2,
        "F2",
        8.5,
        cyan,
        rx,
        bot_y + bot_h + 6.0,
        "F. UPPER-BAND (4-16 KHZ) COHERENCE & MODULATION",
    );
    pdf_rect_fill(&mut p2, card, rx, bot_y, half_w, bot_h);
    pdf_rect_stroke(&mut p2, border, rx, bot_y, half_w, bot_h);
    let draw_series = |stream: &mut String, ys: &[f32], rgb: (f64, f64, f64)| {
        if ys.len() < 2 {
            return;
        }
        let _ = writeln!(stream, "1.0 w {:.3} {:.3} {:.3} RG", rgb.0, rgb.1, rgb.2);
        for (i, &v) in ys.iter().enumerate() {
            let x = rx + 6.0 + (i as f64 / (ys.len() - 1) as f64) * (half_w - 12.0);
            let v_clamped = if v.is_finite() {
                f64::from(v.clamp(0.0, 1.0))
            } else {
                0.0
            };
            let y = bot_y + 14.0 + v_clamped * (bot_h - 22.0);
            let _ = writeln!(stream, "{x:.2} {y:.2} {}", if i == 0 { "m" } else { "l" });
        }
        let _ = writeln!(stream, "S");
    };
    draw_series(
        &mut p2,
        &report.plots.upper_band.before_phase_coherence,
        cyan,
    );
    draw_series(
        &mut p2,
        &report.plots.upper_band.after_phase_coherence,
        emerald,
    );
    draw_series(
        &mut p2,
        &report.plots.upper_band.after_modulation_depth,
        amber,
    );
    pdf_text(
        &mut p2,
        "F3",
        6.5,
        muted,
        rx + 6.0,
        bot_y + 3.0,
        "Cyan: Before Coh | Emerald: After Coh | Amber: After Mod",
    );

    pdf_text(
        &mut p2,
        "F3",
        7.2,
        muted,
        36.0,
        24.0,
        &format!(
            "Generated by VectraCraft via craft-pdf ({CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT}) | Page 2 of 2 - Real Audio Buffer Plots"
        ),
    );

    let cols = report.plots.spectrogram_cols.clamp(1, MAX_SPECTROGRAM_DIM);
    let rows = report.plots.spectrogram_rows.clamp(1, MAX_SPECTROGRAM_DIM);
    let im1_rgb = spectrogram_to_rgb_bytes(
        &report.plots.spectrogram_before_db,
        cols,
        rows,
        [safe_db_lo, safe_db_hi],
    );
    let im2_rgb = spectrogram_to_rgb_bytes(
        &report.plots.spectrogram_after_db,
        cols,
        rows,
        [safe_db_lo, safe_db_hi],
    );
    let im3_rgb =
        diff_spectrogram_to_rgb_bytes(&report.plots.spectrogram_diff_db, cols, rows, safe_diff_hi);

    let pdf_cap = im1_rgb
        .len()
        .checked_mul(3)
        .and_then(|n| n.checked_add(64_000))
        .ok_or("PDF writer buffer capacity overflow")?;
    let mut doc = craft_pdf::classic::Writer::with_capacity(pdf_cap)?;
    doc.object(1, "<< /Type /Catalog /Pages 2 0 R >>")?;
    doc.object(2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>")?;
    doc.object(
        3,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R /F2 6 0 R /F3 7 0 R >> >> /Contents 8 0 R >>",
    )?;
    doc.object(
        4,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R /F2 6 0 R /F3 7 0 R >> /XObject << /Im1 10 0 R /Im2 11 0 R /Im3 12 0 R >> >> /Contents 9 0 R >>",
    )?;
    doc.object(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")?;
    doc.object(
        6,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
    )?;
    doc.object(7, "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>")?;
    doc.stream(8, "", p1.as_bytes())?;
    doc.stream(9, "", p2.as_bytes())?;
    let im_dict = format!(
        "/Type /XObject /Subtype /Image /Width {cols} /Height {rows} /ColorSpace /DeviceRGB /BitsPerComponent 8"
    );
    doc.stream(10, &im_dict, &im1_rgb)?;
    doc.stream(11, &im_dict, &im2_rgb)?;
    doc.stream(12, &im_dict, &im3_rgb)?;
    doc.object(
        13,
        &format!(
            "<< /Title ({}) /Creator (VectraCraft + craft-pdf) >>",
            pdf_escape(&format!("VectraCraft Technical Report - {}", report.title))
        ),
    )?;

    let pdf_bytes = doc.finish(1, Some(13))?;
    atomic_write_bytes(out_path, &pdf_bytes)?;

    Ok(ExportReceipt {
        requested_format: "pdf".into(),
        actual_format: "pdf".into(),
        extension: "pdf".into(),
        content_type: "application/pdf".into(),
        engine: format!(
            "craft-pdf (pinned Git {CRAFT_LIBS_PIN_KIND} {CRAFT_LIBS_PIN_SHORT} via report_export.rs)"
        ),
        fallback_used: false,
        fallback_note: None,
        bytes: pdf_bytes.len(),
        sha256: digest::sha256(&pdf_bytes),
    })
}
