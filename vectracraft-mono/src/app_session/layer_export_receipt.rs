// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Shareable C2PA-aligned Two-Layer (`Layer 1 Raw -> Layer 2 Live Grade`) Master Export Receipt
//! writer (`.before_after_proof.html` + `.json`).

use super::live_vector_grade::{
    clean_s, BeforeAfterMetricsComparison, ExpressiveVectorDials, GradeNodeChain,
    VerticalIntentProfile,
};
use super::AudioArtifact;
use crate::pipeline;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Cryptographic C2PA-aligned Two-Layer Export Receipt written alongside master WAV exports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeforeAfterExportProofReceipt {
    pub schema: String,
    pub master_wav_file: String,
    pub before_sha256: String,
    pub after_sha256: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: usize,
    pub vertical_intent: VerticalIntentProfile,
    pub dials: ExpressiveVectorDials,
    pub grade_nodes: GradeNodeChain,
    pub comparison: BeforeAfterMetricsComparison,
}

fn downsample_envelope_bins(samples: &[f32], bins: usize) -> Vec<f32> {
    let cols = bins.max(8);
    if samples.is_empty() {
        return vec![0.0; cols];
    }
    let mut out = Vec::with_capacity(cols);
    for c in 0..cols {
        let s0 = c * samples.len() / cols;
        let s1 = ((c + 1) * samples.len() / cols)
            .max(s0 + 1)
            .min(samples.len());
        let pk = samples[s0..s1]
            .iter()
            .map(|&v| clean_s(v).abs() as f32)
            .fold(0.0_f32, f32::max);
        out.push(pk.clamp(0.0, 1.0));
    }
    out
}

fn escape_html_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escaped_sha_preview(raw: &str) -> String {
    let prefix: String = raw.chars().take(12).collect();
    escape_html_text(&prefix)
}

/// Write `<stem>.before_after_proof.json` and visual two-layer `<stem>.before_after_proof.html` atomically.
#[allow(clippy::too_many_arguments)]
pub fn write_before_after_export_proof_bundle(
    wav_export_path: &Path,
    before: &AudioArtifact,
    after_left: &[f32],
    after_right: Option<&[f32]>,
    after_sha256: &str,
    dials: ExpressiveVectorDials,
    grade_nodes: GradeNodeChain,
    comparison: &BeforeAfterMetricsComparison,
) -> Result<(PathBuf, PathBuf), String> {
    let parent = wav_export_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = wav_export_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("vectracraft_master");
    let json_path = parent.join(format!("{stem}.before_after_proof.json"));
    let html_path = parent.join(format!("{stem}.before_after_proof.html"));

    let channels = if after_right.is_some() { 2_u16 } else { 1_u16 };
    let receipt = BeforeAfterExportProofReceipt {
        schema: "vectracraft.vx.two_layer_export_receipt.v2".to_owned(),
        master_wav_file: wav_export_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("master.wav")
            .to_owned(),
        before_sha256: before.sha256.clone(),
        after_sha256: after_sha256.to_owned(),
        sample_rate: before.sample_rate,
        channels,
        frames: after_left.len(),
        vertical_intent: dials.intent,
        dials,
        grade_nodes,
        comparison: *comparison,
    };

    let json_bytes = serde_json::to_vec_pretty(&receipt)
        .map_err(|e| format!("Receipt JSON serialize error: {e}"))?;
    pipeline::write_bytes_atomic(&json_path, &json_bytes)
        .map_err(|e| format!("Receipt JSON atomic write failed: {e}"))?;

    let bef_bins = downsample_envelope_bins(&before.samples, 96);
    let aft_bins = downsample_envelope_bins(after_left, 96);
    let mut svg_bars = String::with_capacity(7_200);
    for (idx, (&b_pk, &a_pk)) in bef_bins.iter().zip(aft_bins.iter()).enumerate() {
        let x = 24 + idx * 8;
        let bh = (b_pk * 62.0).max(2.0);
        let ah = (a_pk * 62.0).max(2.0);
        let by = 92.0 - bh;
        let ay = 92.0 - ah;
        svg_bars.push_str(&format!(
            "<rect x=\"{x}\" y=\"{by:.1}\" width=\"5\" height=\"{bh:.1}\" rx=\"1.5\" fill=\"#f59e0b\" opacity=\"0.42\"/>\
<rect x=\"{x}\" y=\"{ay:.1}\" width=\"5\" height=\"{ah:.1}\" rx=\"1.5\" fill=\"#38bdf8\" opacity=\"0.88\"/>"
        ));
    }

    let b = &comparison.before;
    let a = &comparison.after;
    let escaped_stem = escape_html_text(stem);
    let escaped_master_wav = escape_html_text(&receipt.master_wav_file);
    let escaped_before_sha = escaped_sha_preview(&receipt.before_sha256);
    let escaped_after_sha = escaped_sha_preview(&receipt.after_sha256);
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>VectraCraft VX Two-Layer Master Export Receipt — {escaped_stem}</title>\
<style>body{{background:#0b0e14;color:#e5e9f0;font-family:system-ui,-apple-system,sans-serif;margin:28px;}}\
.card{{max-width:860px;background:#121722;border:1px solid #263042;border-radius:10px;padding:22px;}}\
h1{{font-size:18px;margin:0 0 6px;color:#7dd3fc;}}p.sub{{font-size:12px;color:#94a3b8;margin:0 0 16px;font-family:monospace;}}\
table{{width:100%;border-collapse:collapse;margin-top:14px;font-size:13px;}}\
th,td{{padding:8px 10px;border-bottom:1px solid #1e2736;text-align:right;}}\
th:first-child,td:first-child{{text-align:left;color:#cbd5e1;}}\
th{{color:#7dd3fc;font-size:11px;text-transform:uppercase;letter-spacing:.05em;}}</style></head>\
<body><div class=\"card\"><h1>VectraCraft VX · Two-Layer Live Vector Grade Receipt</h1>\
<p class=\"sub\">File: {} · {} Hz · {} ch · Intent: {} ({}-bit) · Active Serial Nodes: {}/3 · L1 SHA-256: {}… → L2 SHA-256: {}…</p>\
<svg viewBox=\"0 0 820 120\" width=\"100%\" height=\"120\" style=\"background:#090c12;border:1px solid #243044;border-radius:6px;\">\
<text x=\"16\" y=\"20\" fill=\"#fbbf24\" font-size=\"11\" font-family=\"monospace\">■ LAYER 1 RAW BEFORE (AMBER SILHOUETTE)</text>\
<text x=\"424\" y=\"20\" fill=\"#38bdf8\" font-size=\"11\" font-family=\"monospace\">■ LAYER 2 LIVE GRADED MASTER (ELECTRIC BLUE)</text>\
{svg_bars}\
</svg>\
<table><thead><tr><th>Acoustic Metric</th><th>Layer 1 Raw</th><th>Layer 2 Graded</th><th>Delta</th></tr></thead><tbody>\
<tr><td>Integrated Loudness (ITU-R BS.1770)</td><td>{:.2} LUFS</td><td>{:.2} LUFS</td><td>{:+.2} LU</td></tr>\
<tr><td>Inter-Sample True Peak (4x)</td><td>{:.2} dBTP</td><td>{:.2} dBTP</td><td>{:+.2} dB</td></tr>\
<tr><td>Flat-Top Clipped Samples</td><td>{}</td><td>{}</td><td>{:+}</td></tr>\
<tr><td>Mains 50/60 Hz Hum Rail</td><td>{:.1} dBFS</td><td>{:.1} dBFS</td><td>{:+.1} dB</td></tr>\
<tr><td>Dynamic Crest Factor</td><td>{:.2} dB</td><td>{:.2} dB</td><td>{:+.2} dB</td></tr>\
<tr><td>Stereo Phase Correlation (Pearson r)</td><td>{:+.3}</td><td>{:+.3}</td><td>{:+.3}</td></tr>\
</tbody></table></div></body></html>\n",
        escaped_master_wav,
        receipt.sample_rate,
        receipt.channels,
        dials.intent.short_label(),
        comparison.export_bit_depth,
        grade_nodes.active_count(),
        escaped_before_sha,
        escaped_after_sha,
        b.integrated_lufs,
        a.integrated_lufs,
        a.integrated_lufs - b.integrated_lufs,
        b.true_peak_dbtp,
        a.true_peak_dbtp,
        a.true_peak_dbtp - b.true_peak_dbtp,
        b.clipped_peaks,
        a.clipped_peaks,
        (a.clipped_peaks as isize) - (b.clipped_peaks as isize),
        b.mains_hum_db,
        a.mains_hum_db,
        a.mains_hum_db - b.mains_hum_db,
        b.crest_db,
        a.crest_db,
        a.crest_db - b.crest_db,
        b.stereo_correlation_r,
        a.stereo_correlation_r,
        a.stereo_correlation_r - b.stereo_correlation_r,
    );

    pipeline::write_bytes_atomic(&html_path, html.as_bytes())
        .map_err(|e| format!("Receipt HTML atomic write failed: {e}"))?;
    Ok((html_path, json_path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_session::live_vector_grade::{
        render_live_graded_stereo_buffers, LiveGradeMonitorMode, TransducerPreviewTarget,
    };
    use crate::app_session::stereo_planes::scan_artifact_fault_ghosts;
    use crate::app_session::AudioOrigin;

    #[test]
    fn live_grade_nodes_heal_clips_notch_60hz_hum_bypass_cleanly_and_write_receipt() {
        let sr = 48_000_u32;
        let n = 24_000_usize;
        let mut raw = Vec::with_capacity(n);
        for i in 0..n {
            let t = (i as f64) / (sr as f64);
            let s = 0.75 * (std::f64::consts::TAU * 330.0 * t).sin()
                + 0.08 * (std::f64::consts::TAU * 60.0 * t).sin();
            raw.push(s.clamp(-1.0, 1.0) as f32);
        }
        for s in &mut raw[3_000..3_012] {
            *s = 1.0;
        }
        let before = AudioArtifact::new_stereo(
            1,
            AudioOrigin::OriginalSource,
            sr,
            raw.clone(),
            raw,
            None,
            "before".to_owned(),
        )
        .expect("valid stereo");
        let scan = scan_artifact_fault_ghosts(&before);
        let dials = ExpressiveVectorDials::for_intent(VerticalIntentProfile::PodcastBroadcast);
        let nodes_all = GradeNodeChain::default();

        let (exp_l, exp_r, cmp) = render_live_graded_stereo_buffers(
            &before,
            &before,
            &scan,
            dials,
            nodes_all,
            LiveGradeMonitorMode::MasterDeliveryRecipe,
            TransducerPreviewTarget::StudioNeutral,
        );
        assert!(cmp.before.clipped_peaks >= 12);
        assert_eq!(cmp.after.clipped_peaks, 0);
        assert!(cmp.after.mains_hum_db < cmp.before.mains_hum_db - 12.0);
        assert!(cmp.after.true_peak_dbtp <= dials.intent.true_peak_ceiling_dbtp() + 0.35);

        // Bypassing Node 01 leaves the 60 Hz hum rail un-notched compared to active Node 01.
        let mut nodes_no_cleanse = GradeNodeChain::default();
        assert!(!nodes_no_cleanse.toggle_node(1));
        let (_, _, cmp_bypassed) = render_live_graded_stereo_buffers(
            &before,
            &before,
            &scan,
            dials,
            nodes_no_cleanse,
            LiveGradeMonitorMode::MasterDeliveryRecipe,
            TransducerPreviewTarget::StudioNeutral,
        );
        assert!(cmp_bypassed.after.mains_hum_db > cmp.after.mains_hum_db + 5.0);

        let tmp =
            std::env::temp_dir().join(format!("vx_layer_receipt_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let wav_p = tmp.join("episode_master.wav");
        let (html_p, json_p) = write_before_after_export_proof_bundle(
            &wav_p,
            &before,
            &exp_l,
            Some(&exp_r),
            "after-sha-demo-1234567890",
            dials,
            nodes_all,
            &cmp,
        )
        .expect("receipt bundle writes cleanly");
        assert!(html_p.is_file());
        assert!(json_p.is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn receipt_bundle_escapes_html_special_chars_in_filename_and_stem() {
        let sr = 48_000_u32;
        let samples = vec![0.25_f32; 4_800];
        let before = AudioArtifact::new_mono(
            1,
            AudioOrigin::OriginalSource,
            sr,
            samples.clone(),
            None,
            "escape-test".to_owned(),
        )
        .expect("valid mono artifact");
        let scan = scan_artifact_fault_ghosts(&before);
        let dials = ExpressiveVectorDials::default();
        let nodes = GradeNodeChain::default();
        let (exp_l, _, cmp) = render_live_graded_stereo_buffers(
            &before,
            &before,
            &scan,
            dials,
            nodes,
            LiveGradeMonitorMode::MasterDeliveryRecipe,
            TransducerPreviewTarget::StudioNeutral,
        );
        let tmp =
            std::env::temp_dir().join(format!("vx_layer_receipt_escape_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let wav_p = tmp.join("R&B_<img src=x onerror='alert(\"1\")'>.wav");
        let (html_p, _) = write_before_after_export_proof_bundle(
            &wav_p,
            &before,
            &exp_l,
            None,
            "sha<1>&\"'",
            dials,
            nodes,
            &cmp,
        )
        .expect("escaped receipt writes cleanly");
        let html_body = std::fs::read_to_string(&html_p).expect("read receipt html");
        assert!(!html_body.contains("<img src=x"));
        assert!(
            html_body.contains("R&amp;B_&lt;img src=x onerror=&#39;alert(&quot;1&quot;)&#39;&gt;")
        );
        assert!(html_body.contains("sha&lt;1&gt;&amp;&quot;&#39;"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
