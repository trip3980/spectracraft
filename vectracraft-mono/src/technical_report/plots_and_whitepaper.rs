// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Waveform/spectrogram viewer plots and Markdown technical white-paper formatter spoke.
use super::*;

fn downsample_waveform(samples: &[f32], bins: usize) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(bins);
    if samples.is_empty() || bins == 0 {
        return out;
    }
    for b in 0..bins {
        let start = (b * samples.len()) / bins;
        let end = (((b + 1) * samples.len()) / bins)
            .max(start + 1)
            .min(samples.len());
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for &s in &samples[start..end] {
            let v = if s.is_finite() { s } else { 0.0 };
            if v < lo {
                lo = v;
            }
            if v > hi {
                hi = v;
            }
        }
        if !lo.is_finite() {
            lo = 0.0;
            hi = 0.0;
        }
        out.push([lo, hi]);
    }
    out
}

type LogSpectrogramGrid = (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>);

fn compute_log_spectrogram_grid(
    samples: &[f32],
    rate: u32,
    cols: usize,
    rows: usize,
    min_hz: f64,
    max_hz: f64,
    db_floor: f32,
) -> LogSpectrogramGrid {
    let nfft = if rate > 48_000 {
        4096_usize
    } else {
        2048_usize
    };
    let n_bins = nfft / 2 + 1;
    let fs = f64::from(rate);
    let bin_hz = fs / nfft as f64;
    let win: Vec<f64> = (0..nfft)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / nfft as f64).cos()))
        .collect();
    let win_sum: f64 = win.iter().sum::<f64>().max(1.0);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut buf = vec![Complex::new(0.0_f64, 0.0_f64); nfft];

    let log_lo = min_hz.max(10.0).ln();
    let log_hi = max_hz.max(min_hz + 10.0).ln();
    let freq_hz: Vec<f32> = (0..rows)
        .map(|r| {
            let u = (r as f64 + 0.5) / rows as f64;
            (log_lo + u * (log_hi - log_lo)).exp() as f32
        })
        .collect();

    let mut grid = vec![db_floor; rows * cols];
    let has_upper_band = fs * 0.5 > 4_000.0 + bin_hz && n_bins >= 3;
    let hi_lo = ((4_000.0 / bin_hz).ceil() as usize).clamp(1, n_bins.saturating_sub(2).max(1));
    let hi_hi =
        ((16_000.0 / bin_hz).floor() as usize).clamp(hi_lo, n_bins.saturating_sub(2).max(hi_lo));
    let mut times_s = Vec::with_capacity(cols);
    let mut upper_coh = Vec::with_capacity(cols);
    let mut upper_mod = Vec::with_capacity(cols);
    let mut prev_phase = vec![0.0_f64; n_bins];
    let mut prev_dphase = vec![0.0_f64; n_bins];
    let mut hi_env_series = Vec::with_capacity(cols);

    for col in 0..cols {
        let center = if samples.len() <= 1 {
            0
        } else {
            ((col as f64 + 0.5) * (samples.len() as f64) / (cols as f64)).round() as usize
        };
        times_s.push((center as f64 / fs) as f32);
        let half = nfft / 2;
        for i in 0..nfft {
            let idx = (center + i).checked_sub(half);
            let s = idx.and_then(|j| samples.get(j)).copied().unwrap_or(0.0);
            let v = if s.is_finite() { f64::from(s) } else { 0.0 };
            buf[i] = Complex::new(v * win[i], 0.0);
        }
        fft.process(&mut buf);

        for row in 0..rows {
            let f_lo = (log_lo + (row as f64 / rows as f64) * (log_hi - log_lo)).exp();
            let f_hi = (log_lo + ((row + 1) as f64 / rows as f64) * (log_hi - log_lo)).exp();
            let k0 = ((f_lo / bin_hz).floor() as usize).clamp(1, n_bins - 1);
            let k1 = ((f_hi / bin_hz).ceil() as usize).clamp(k0, n_bins - 1);
            let mut max_mag = 0.0_f64;
            for z in &buf[k0..=k1] {
                let m = 2.0 * z.norm() / win_sum;
                if m > max_mag {
                    max_mag = m;
                }
            }
            let db = (20.0 * max_mag.max(1e-9).log10()) as f32;
            grid[row * cols + col] = db.clamp(db_floor, 0.0);
        }

        // Upper-band (4-16 kHz) phase coherence and amplitude envelope at this column.
        // Skip when Nyquist <= 4 kHz (e.g. 8 kHz audio) so real-only Nyquist bin sign flips
        // are never misinterpreted as 4-16 kHz phase coherence.
        let mut coh_re = 0.0_f64;
        let mut coh_im = 0.0_f64;
        let mut coh_w = 0.0_f64;
        let mut hi_pow = 0.0_f64;
        if has_upper_band {
            for k in hi_lo..=hi_hi {
                let mag = 2.0 * buf[k].norm() / win_sum;
                hi_pow += mag * mag;
                let ph = buf[k].arg();
                if col >= 1 {
                    let mut dp = ph - prev_phase[k];
                    while dp > std::f64::consts::PI {
                        dp -= TAU;
                    }
                    while dp < -std::f64::consts::PI {
                        dp += TAU;
                    }
                    if col >= 2 {
                        let ddp = dp - prev_dphase[k];
                        coh_re += mag * ddp.cos();
                        coh_im += mag * ddp.sin();
                        coh_w += mag;
                    }
                    prev_dphase[k] = dp;
                }
                prev_phase[k] = ph;
            }
        }
        hi_env_series.push(hi_pow.sqrt());
        let coh = if has_upper_band && col >= 2 && coh_w > 1e-8 {
            ((coh_re * coh_re + coh_im * coh_im).sqrt() / coh_w).clamp(0.0, 1.0)
        } else {
            0.0
        };
        upper_coh.push(coh as f32);
    }

    // Sliding-window modulation depth (7-column window CV)
    for col in 0..cols {
        let lo = col.saturating_sub(3);
        let hi = (col + 4).min(cols);
        let slice = &hi_env_series[lo..hi];
        let mean = slice.iter().sum::<f64>() / slice.len().max(1) as f64;
        let md = if mean > 1e-6 {
            let var = slice.iter().map(|&v| (v - mean) * (v - mean)).sum::<f64>()
                / slice.len().max(1) as f64;
            (var.sqrt() / mean).clamp(0.0, 1.5)
        } else {
            0.0
        };
        upper_mod.push(md as f32);
    }

    (freq_hz, grid, times_s, upper_coh, upper_mod)
}

fn build_viewer_plots(
    before_samples: &[f32],
    after_samples: &[f32],
    rate: u32,
    before: &BeforeReport,
    after: &AfterReport,
) -> ReportViewerPlots {
    let max_len = before_samples.len().max(after_samples.len()).max(1);
    let duration_s = max_len as f64 / f64::from(rate);
    let max_hz = (f64::from(rate) * 0.49).min(20_000.0);

    // Zero-pad the shorter buffer strictly for aligned viewer plots so before/after waveforms,
    // spectrograms, diff maps, and time ticks share the exact same `[0, duration_s]` axis
    // when `after_samples` preserves an un-truncated Stage 4 room decay tail.
    let before_aligned: std::borrow::Cow<'_, [f32]> = if before_samples.len() < max_len {
        let mut padded = Vec::with_capacity(max_len);
        padded.extend_from_slice(before_samples);
        padded.resize(max_len, 0.0);
        std::borrow::Cow::Owned(padded)
    } else {
        std::borrow::Cow::Borrowed(before_samples)
    };
    let after_aligned: std::borrow::Cow<'_, [f32]> = if after_samples.len() < max_len {
        let mut padded = Vec::with_capacity(max_len);
        padded.extend_from_slice(after_samples);
        padded.resize(max_len, 0.0);
        std::borrow::Cow::Owned(padded)
    } else {
        std::borrow::Cow::Borrowed(after_samples)
    };

    let peak_b = before_samples
        .iter()
        .filter(|v| v.is_finite())
        .fold(0.0_f32, |m, &v| m.max(v.abs()));
    let peak_a = after_samples
        .iter()
        .filter(|v| v.is_finite())
        .fold(0.0_f32, |m, &v| m.max(v.abs()));
    let waveform_scale_linear = peak_b.max(peak_a).max(1e-4);

    let waveform_bins = 240_usize;
    let waveform_before = downsample_waveform(&before_aligned, waveform_bins);
    let waveform_after = downsample_waveform(&after_aligned, waveform_bins);

    let residual: Vec<f32> = (0..max_len)
        .map(|i| {
            let a = if after_aligned[i].is_finite() {
                after_aligned[i]
            } else {
                0.0
            };
            let b = if before_aligned[i].is_finite() {
                before_aligned[i]
            } else {
                0.0
            };
            a - b
        })
        .collect();
    let residual_waveform = downsample_waveform(&residual, waveform_bins);

    let cols = 160_usize;
    let rows = 64_usize;
    let db_floor = -96.0_f32;
    let (freq_hz, spec_before, times_s, coh_b, mod_b) =
        compute_log_spectrogram_grid(&before_aligned, rate, cols, rows, 20.0, max_hz, db_floor);
    let (_, spec_after, _, coh_a, mod_a) =
        compute_log_spectrogram_grid(&after_aligned, rate, cols, rows, 20.0, max_hz, db_floor);
    let spec_diff: Vec<f32> = spec_after
        .iter()
        .zip(&spec_before)
        .map(|(&a, &b)| (a - b).clamp(-24.0, 24.0))
        .collect();

    let third_octave = ThirdOctavePlot {
        centers_hz: THIRD_OCTAVE_CENTERS_HZ.iter().map(|&f| f as f32).collect(),
        before_db: before.third_octave_dbfs.iter().map(|&v| v as f32).collect(),
        after_db: after.third_octave_dbfs.iter().map(|&v| v as f32).collect(),
        delta_db: after
            .third_octave_dbfs
            .iter()
            .zip(&before.third_octave_dbfs)
            .map(|(&a, &b)| (a - b) as f32)
            .collect(),
        db_range: [-96.0, 0.0],
    };

    let upper_band = UpperBandDiagnosticPlot {
        band_hz: [4_000.0, 16_000.0],
        times_s,
        before_phase_coherence: coh_b,
        after_phase_coherence: coh_a,
        before_modulation_depth: mod_b,
        after_modulation_depth: mod_a,
    };

    ReportViewerPlots {
        sample_rate: rate,
        duration_s,
        max_hz: max_hz as f32,
        waveform_scale_linear,
        waveform_bins,
        waveform_before,
        waveform_after,
        residual_waveform,
        spectrogram_cols: cols,
        spectrogram_rows: rows,
        spectrogram_freq_hz: freq_hz,
        spectrogram_db_range: [db_floor, 0.0],
        diff_db_range: [-24.0, 24.0],
        spectrogram_before_db: spec_before,
        spectrogram_after_db: spec_after,
        spectrogram_diff_db: spec_diff,
        third_octave,
        upper_band,
    }
}

fn escape_md_inline(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        if ch == '\r' || ch == '\n' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = ch == ' ';
        }
    }
    out.trim().to_string()
}

fn escape_md_cell(raw: &str) -> String {
    escape_md_inline(raw).replace('|', "\\|")
}

fn format_whitepaper_markdown(
    title: &str,
    pipeline_label: &str,
    before: &BeforeReport,
    after: &AfterReport,
    comparison: &ComparisonSummary,
    craft_libs: &CraftLibsIntegration,
) -> String {
    let mut md = String::with_capacity(4096);
    let safe_title = escape_md_inline(title);
    let safe_pipeline = escape_md_inline(pipeline_label);
    let _ = writeln!(md, "# VectraCraft Technical White Paper — {safe_title}");
    let _ = writeln!(md);
    let _ = writeln!(md, "- **Pipeline**: {safe_pipeline}");
    let _ = writeln!(
        md,
        "- **Format**: {:.1} kHz mono · {:.3} s ({} samples before / {} samples after)",
        f64::from(before.sample_rate) / 1000.0,
        before.duration_s,
        before.samples,
        after.samples
    );
    let _ = writeln!(
        md,
        "- **Methodology**: Strictly blind analysis (`Before` inspects raw input only; `After` inspects final export only; `Comparison` reports numeric deltas only after both blind passes complete)."
    );
    let _ = writeln!(md);

    let _ = writeln!(md, "## 1. Comparison Summary (Significant Numeric Deltas)");
    let _ = writeln!(md);
    if let Some(ref note) = comparison.span_mismatch_note {
        let _ = writeln!(md, "> **Span alignment note**: {}", escape_md_inline(note));
        let _ = writeln!(md);
    }
    let _ = writeln!(md, "| Metric | Before | After | Delta |");
    let _ = writeln!(md, "| --- | --- | --- | --- |");
    for d in &comparison.deltas {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            escape_md_cell(&d.metric),
            escape_md_cell(&d.before_value),
            escape_md_cell(&d.after_value),
            escape_md_cell(&d.summary)
        );
    }
    let _ = writeln!(md);

    let _ = writeln!(md, "## 2. Before Analysis (Blind — Raw Input Only)");
    let _ = writeln!(md);
    let _ = writeln!(md, "| Category | Metric | Value | Tag | Notes |");
    let _ = writeln!(md, "| --- | --- | --- | --- | --- |");
    for f in &before.findings {
        let _ = writeln!(
            md,
            "| {} | {} | {} | `{}` | {} |",
            escape_md_cell(&f.category),
            escape_md_cell(&f.label),
            escape_md_cell(&f.value),
            escape_md_cell(f.tag.label()),
            escape_md_cell(&f.detail)
        );
    }
    let _ = writeln!(md);

    let _ = writeln!(md, "## 3. After Analysis (Blind — Final Export Only)");
    let _ = writeln!(md);
    let _ = writeln!(md, "| Category | Metric | Value | Tag | Notes |");
    let _ = writeln!(md, "| --- | --- | --- | --- | --- |");
    for f in &after.findings {
        let _ = writeln!(
            md,
            "| {} | {} | {} | `{}` | {} |",
            escape_md_cell(&f.category),
            escape_md_cell(&f.label),
            escape_md_cell(&f.value),
            escape_md_cell(f.tag.label()),
            escape_md_cell(&f.detail)
        );
    }
    let _ = writeln!(md);

    let _ = writeln!(md, "## 4. Export Libraries & Fallbacks");
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "- **craft-libs crates used**: {}",
        escape_md_inline(&craft_libs.crates_used.join(", "))
    );
    let _ = writeln!(
        md,
        "- **Unavailable / fallback notes**: {}",
        escape_md_inline(&craft_libs.unavailable_fallbacks.join(" "))
    );
    md
}

/// Top-level blind Before-and-After technical report builder.
/// Runs `analyze_before_blind` and `analyze_after_blind` independently, then computes
/// `build_comparison_summary` and shared-scale viewer plots from the real audio buffers.
pub fn build_technical_report(
    before_samples: &[f32],
    after_samples: &[f32],
    rate: u32,
    title: &str,
    pipeline_label: &str,
) -> Result<TechnicalReport> {
    let before = analyze_before_blind(before_samples, rate)?;
    let after = analyze_after_blind(after_samples, rate)?;
    let comparison = if before_samples.len() != after_samples.len() {
        let common_len = before_samples.len().min(after_samples.len());
        let before_common = analyze_before_blind(&before_samples[..common_len], rate)?;
        let after_common = analyze_after_blind(&after_samples[..common_len], rate)?;
        let mut cmp = build_comparison_summary(&before_common, &after_common);
        cmp.common_span_samples = Some(common_len);
        cmp.span_mismatch_note = Some(format!(
            "Buffer lengths differed (before={} samples / {:.3} s, after={} samples / {:.3} s); comparison deltas were computed over the aligned common span of {} samples ({:.3} s) so unrendered tail regions cannot distort defect deltas.",
            before_samples.len(),
            before_samples.len() as f64 / f64::from(rate),
            after_samples.len(),
            after_samples.len() as f64 / f64::from(rate),
            common_len,
            common_len as f64 / f64::from(rate),
        ));
        cmp
    } else {
        build_comparison_summary(&before, &after)
    };
    let plots = build_viewer_plots(before_samples, after_samples, rate, &before, &after);
    let craft_libs = crate::report_export::craft_libs_integration_summary();
    let whitepaper_markdown = format_whitepaper_markdown(
        title,
        pipeline_label,
        &before,
        &after,
        &comparison,
        &craft_libs,
    );

    Ok(TechnicalReport {
        schema_version: 1,
        title: title.to_string(),
        pipeline_label: pipeline_label.to_string(),
        before,
        after,
        comparison,
        plots,
        whitepaper_markdown,
        craft_libs,
    })
}

// Export functions (`export_report`, `export_report_pdf_craft`, `export_report_markdown`)
// are isolated in `crate::report_export` and re-exported at the top of this module.
