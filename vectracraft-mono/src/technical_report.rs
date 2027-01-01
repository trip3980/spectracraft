// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Blind Before-and-After Technical Report Engine + Dark-Mode PDF/Markdown Export.
//!
//! Architectural guarantees:
//! - `analyze_before_blind(raw, rate)` inspects ONLY the raw input buffer (or Bedroom
//!   Translator private copy) with zero access to the final export or pipeline settings.
//! - `analyze_after_blind(final_out, rate)` inspects ONLY the final exported buffer with
//!   zero access to the Before report or raw input samples.
//! - `build_comparison_summary(&before, &after)` runs strictly AFTER both blind reports
//!   exist and lists only significant numeric deltas without narrative invention.
//! - Stage 1 dry physics, additive re-pick, and continuous-bend behavior are never altered.
//! - All `storytold/craft-libs` calls (`craft-pdf`, `craft-atomic`, `craft-wordmodel`, `craft-docx`)
//!   are isolated inside the thin `crate::report_export` compatibility layer so future pin bumps
//!   affect only that module while native desktop stays on GPUI.

use crate::{acoustics_physics, research_diagnostics, translation_layer, Result};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use std::fmt::Write as _;

#[cfg(feature = "docx")]
pub use crate::report_export::export_report_docx_craft;
pub use crate::report_export::{export_report, export_report_markdown, export_report_pdf_craft};

/// Standard ISO 28 one-third-octave center frequencies (Hz) spanning 25 Hz .. 16 kHz.
pub const THIRD_OCTAVE_CENTERS_HZ: [f64; 28] = [
    25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0,
    630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0,
    10000.0, 12500.0,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceTag {
    Measured,
    Inferred,
}

impl EvidenceTag {
    pub fn label(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Inferred => "inferred",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportFinding {
    pub category: String,
    pub label: String,
    pub value: String,
    pub tag: EvidenceTag,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpectralBalance {
    pub centroid_hz: f64,
    pub tilt_db_per_oct: f64,
    pub low_band_dbfs: f64,
    pub mid_band_dbfs: f64,
    pub presence_band_dbfs: f64,
    pub air_band_dbfs: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HarmonicSignature {
    pub fundamental_range_hz: [f64; 2],
    pub median_f0_hz: f64,
    pub harmonic_to_noise_ratio_db: f64,
    pub odd_even_harmonic_ratio_db: f64,
    pub mean_attack_sharpness: f64,
    pub mean_decay_rate_db_per_s: f64,
    pub spectral_rolloff_95_hz: f64,
    pub harmonic_richness_partials: f64,
    pub voiced_frame_fraction: f64,
    pub harmonic_profile_summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InstrumentSignature {
    pub inferred_family: String,
    pub display_name: String,
    pub confidence: f64,
    pub detected_foreign_signatures: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpatialSignature {
    pub direct_to_reverberant_ratio_db: f64,
    pub early_reflection_delay_ms: Option<f64>,
    pub estimated_mic_distance_ft: Option<f64>,
    pub estimated_source_height_ft: Option<f64>,
    pub spatial_assessment: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomSignature {
    pub estimated_rt60_s: Option<f64>,
    pub hf_damping_ratio_db: f64,
    pub early_reflection_energy_db: f64,
    pub inferred_room_type: String,
    pub inferred_material_class: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MicSignature {
    pub sub_55hz_rolloff_db: f64,
    pub low_mid_warmth_200hz_db: f64,
    pub presence_3_to_6khz_db: f64,
    pub hf_rolloff_above_10khz_db: f64,
    pub effective_bandwidth_hz: f64,
    pub sm7_signature_score: f64,
    pub matches_sm7_class: bool,
    pub inferred_mic_model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlindSignatureProfile {
    pub instrument: InstrumentSignature,
    pub harmonic: HarmonicSignature,
    pub spatial: SpatialSignature,
    pub room: RoomSignature,
    pub mic: MicSignature,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptureConditionsSpec {
    pub source_height_ft: f64,
    pub source_centered: bool,
    pub mic_model: String,
    pub mic_distance_ft: f64,
    pub room_dimensions_ft: [f64; 3],
    pub room_material: String,
}

impl CaptureConditionsSpec {
    /// Standard initial capture conditions: 5 ft source height at center of a
    /// 10 × 10 × 10 ft padded room, Shure SM7 at 2 ft distance.
    pub fn sm7_padded_10ft_reference() -> Self {
        Self {
            source_height_ft: 5.0,
            source_centered: true,
            mic_model: "Shure SM7".into(),
            mic_distance_ft: 2.0,
            room_dimensions_ft: [10.0, 10.0, 10.0],
            room_material: "padded".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignatureCheckItem {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignatureVerificationReport {
    pub generated_after_both_blind_reports: bool,
    pub expected_conditions: CaptureConditionsSpec,
    pub no_foreign_instrument_signatures: bool,
    pub original_archive_signatures_absent: bool,
    pub applied_sm7_and_padded_room_match: bool,
    pub harmonic_content_consistent: bool,
    pub all_passed: bool,
    pub checks: Vec<SignatureCheckItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeforeReport {
    pub blind_scope: String,
    pub sample_rate: u32,
    pub samples: usize,
    pub duration_s: f64,
    pub rms_dbfs: f64,
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub integrated_lufs: f64,
    pub noise_floor_dbfs: f64,
    pub estimated_snr_db: f64,
    pub dynamic_range_db: f64,
    pub crest_factor_db: f64,
    pub dc_offset: f64,
    pub dc_offset_dbfs: f64,
    pub dc_present: bool,
    pub clipped_samples: usize,
    pub clipping_present: bool,
    pub hum_50hz_db: f64,
    pub hum_60hz_db: f64,
    pub detected_mains_hum_hz: Option<f64>,
    pub stationary_noise_ratio: f64,
    pub spectral_balance: SpectralBalance,
    pub third_octave_dbfs: Vec<f64>,
    pub body_100hz_prominence_db: f64,
    pub body_200hz_prominence_db: f64,
    pub upper_band_shimmer_index: f64,
    pub upper_band_phase_coherence: f64,
    pub dropout_count: usize,
    pub click_count: usize,
    pub estimated_rt60_s: Option<f64>,
    pub mic_room_signature: String,
    #[serde(default)]
    pub signatures: BlindSignatureProfile,
    pub parseval_verified: bool,
    pub parseval_max_rel_err: f64,
    pub findings: Vec<ReportFinding>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AfterReport {
    pub blind_scope: String,
    pub sample_rate: u32,
    pub samples: usize,
    pub duration_s: f64,
    pub rms_dbfs: f64,
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub integrated_lufs: f64,
    pub residual_noise_dbfs: f64,
    pub estimated_snr_db: f64,
    pub dynamic_range_db: f64,
    pub crest_factor_db: f64,
    pub dc_offset: f64,
    pub dc_offset_dbfs: f64,
    pub dc_present: bool,
    pub clipped_samples: usize,
    pub clipping_present: bool,
    pub hum_50hz_db: f64,
    pub hum_60hz_db: f64,
    pub detected_mains_hum_hz: Option<f64>,
    pub stationary_noise_ratio: f64,
    pub spectral_balance: SpectralBalance,
    pub third_octave_dbfs: Vec<f64>,
    pub body_100hz_prominence_db: f64,
    pub body_200hz_prominence_db: f64,
    pub body_resonance_visible: bool,
    pub upper_band_shimmer_index: f64,
    pub upper_band_phase_coherence: f64,
    pub dropout_count: usize,
    pub click_count: usize,
    pub room_tail_rt60_s: Option<f64>,
    pub tail_decay_dbfs: f64,
    pub defects_summary: String,
    #[serde(default)]
    pub signatures: BlindSignatureProfile,
    pub parseval_verified: bool,
    pub parseval_max_rel_err: f64,
    pub findings: Vec<ReportFinding>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeltaItem {
    pub metric: String,
    pub summary: String,
    pub before_value: String,
    pub after_value: String,
    pub delta_numeric: Option<f64>,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComparisonSummary {
    pub generated_after_both_blind_reports: bool,
    pub deltas: Vec<DeltaItem>,
    pub body_resonance_peaks_noted: bool,
    pub no_unexpected_dropouts_or_clicks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common_span_samples: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_mismatch_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThirdOctavePlot {
    pub centers_hz: Vec<f32>,
    pub before_db: Vec<f32>,
    pub after_db: Vec<f32>,
    pub delta_db: Vec<f32>,
    pub db_range: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpperBandDiagnosticPlot {
    pub band_hz: [f32; 2],
    pub times_s: Vec<f32>,
    pub before_phase_coherence: Vec<f32>,
    pub after_phase_coherence: Vec<f32>,
    pub before_modulation_depth: Vec<f32>,
    pub after_modulation_depth: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportViewerPlots {
    pub sample_rate: u32,
    pub duration_s: f64,
    pub max_hz: f32,
    pub waveform_scale_linear: f32,
    pub waveform_bins: usize,
    pub waveform_before: Vec<[f32; 2]>,
    pub waveform_after: Vec<[f32; 2]>,
    pub residual_waveform: Vec<[f32; 2]>,
    pub spectrogram_cols: usize,
    pub spectrogram_rows: usize,
    pub spectrogram_freq_hz: Vec<f32>,
    pub spectrogram_db_range: [f32; 2],
    pub diff_db_range: [f32; 2],
    /// Flattened row-major `[row * cols + col]`, row 0 = lowest frequency (`20 Hz`).
    pub spectrogram_before_db: Vec<f32>,
    pub spectrogram_after_db: Vec<f32>,
    pub spectrogram_diff_db: Vec<f32>,
    pub third_octave: ThirdOctavePlot,
    pub upper_band: UpperBandDiagnosticPlot,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CraftLibsIntegration {
    pub crates_used: Vec<String>,
    pub unavailable_fallbacks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TechnicalReport {
    pub schema_version: u32,
    pub title: String,
    pub pipeline_label: String,
    pub before: BeforeReport,
    pub after: AfterReport,
    pub comparison: ComparisonSummary,
    pub plots: ReportViewerPlots,
    pub whitepaper_markdown: String,
    pub craft_libs: CraftLibsIntegration,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportReceipt {
    pub requested_format: String,
    pub actual_format: String,
    pub extension: String,
    pub content_type: String,
    pub engine: String,
    pub fallback_used: bool,
    pub fallback_note: Option<String>,
    pub bytes: usize,
    pub sha256: String,
}

// ======================= BLIND ACOUSTIC ANALYSIS CORE =======================

struct BlindMetrics {
    sample_rate: u32,
    samples: usize,
    duration_s: f64,
    rms_dbfs: f64,
    sample_peak_dbfs: f64,
    true_peak_dbtp: f64,
    integrated_lufs: f64,
    noise_floor_dbfs: f64,
    estimated_snr_db: f64,
    dynamic_range_db: f64,
    crest_factor_db: f64,
    dc_offset: f64,
    dc_offset_dbfs: f64,
    dc_present: bool,
    clipped_samples: usize,
    clipping_present: bool,
    hum_50hz_db: f64,
    hum_60hz_db: f64,
    detected_mains_hum_hz: Option<f64>,
    stationary_noise_ratio: f64,
    spectral_balance: SpectralBalance,
    third_octave_dbfs: Vec<f64>,
    body_100hz_prominence_db: f64,
    body_200hz_prominence_db: f64,
    upper_band_shimmer_index: f64,
    upper_band_phase_coherence: f64,
    dropout_count: usize,
    click_count: usize,
    estimated_rt60_s: Option<f64>,
    tail_decay_dbfs: f64,
    signatures: BlindSignatureProfile,
    parseval_verified: bool,
    parseval_max_rel_err: f64,
}

fn db_from_power(p: f64) -> f64 {
    if !p.is_finite() || p <= 1e-24 {
        -120.0
    } else {
        (10.0 * p.log10()).clamp(-120.0, 24.0)
    }
}

fn db_from_amp(a: f64) -> f64 {
    if !a.is_finite() || a <= 1e-12 {
        -120.0
    } else {
        (20.0 * a.log10()).clamp(-120.0, 24.0)
    }
}

fn probe_narrowband_tone_db(samples: &[f32], fs: f64, freq_hz: f64) -> f64 {
    if samples.len() < 512
        || !fs.is_finite()
        || !freq_hz.is_finite()
        || freq_hz <= 0.0
        || freq_hz >= fs * 0.48
    {
        return -120.0;
    }
    let block_len = ((fs * 0.25).round() as usize).clamp(512, samples.len());
    let hop = (block_len / 2).max(1);
    let win: Vec<f64> = (0..block_len)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / block_len as f64).cos()))
        .collect();
    let win_sum: f64 = win.iter().sum::<f64>().max(1.0);
    let w = TAU * freq_hz / fs;

    let mut powers = Vec::new();
    let mut start = 0usize;
    while start + block_len <= samples.len() {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for i in 0..block_len {
            let s = samples[start + i];
            let v = if s.is_finite() {
                f64::from(s) * win[i]
            } else {
                0.0
            };
            let (sn, cs) = (w * i as f64).sin_cos();
            re += v * cs;
            im -= v * sn;
        }
        // Hann-windowed sine RMS power = 2 * |X|^2 / (sum w)^2
        let rms_power = 2.0 * (re * re + im * im) / (win_sum * win_sum);
        powers.push(rms_power);
        start += hop;
    }
    if powers.is_empty() {
        return -120.0;
    }
    // Lower-quartile (20th percentile) measures persistent stationary hum rather than transient sweeps.
    powers.sort_by(f64::total_cmp);
    let idx = ((powers.len() as f64 * 0.20).floor() as usize).min(powers.len() - 1);
    db_from_power(powers[idx])
}

mod blind_measurement;
mod blind_signatures;
mod plots_and_whitepaper;
use self::blind_measurement::measure_single_signal_blind;
use self::blind_signatures::extract_blind_signatures;
pub use self::plots_and_whitepaper::build_technical_report;

fn append_blind_signature_findings(findings: &mut Vec<ReportFinding>, sig: &BlindSignatureProfile) {
    findings.push(ReportFinding {
        category: "Instrument Type".into(),
        label: "Blind instrument classification".into(),
        value: format!(
            "{} (conf {:.0}%)",
            sig.instrument.display_name,
            sig.instrument.confidence * 100.0
        ),
        tag: EvidenceTag::Inferred,
        detail: if sig.instrument.detected_foreign_signatures.is_empty() {
            format!(
                "Family `{}`; zero foreign instrument signatures detected",
                sig.instrument.inferred_family
            )
        } else {
            format!(
                "Family `{}`; anomalies: {}",
                sig.instrument.inferred_family,
                sig.instrument.detected_foreign_signatures.join("; ")
            )
        },
    });
    findings.push(ReportFinding {
        category: "Harmonic Structure".into(),
        label: "F0 register, HNR & partial balance".into(),
        value: format!(
            "F0 {:.1} Hz ({:.0}–{:.0} Hz) · HNR {:.1} dB · Odd/Even {:+.1} dB",
            sig.harmonic.median_f0_hz,
            sig.harmonic.fundamental_range_hz[0],
            sig.harmonic.fundamental_range_hz[1],
            sig.harmonic.harmonic_to_noise_ratio_db,
            sig.harmonic.odd_even_harmonic_ratio_db
        ),
        tag: EvidenceTag::Measured,
        detail: format!(
            "Attack rise {:.1} dB · Decay {:.1} dB/s · 95% rolloff {:.0} Hz · ~{:.1} partials",
            sig.harmonic.mean_attack_sharpness,
            sig.harmonic.mean_decay_rate_db_per_s,
            sig.harmonic.spectral_rolloff_95_hz,
            sig.harmonic.harmonic_richness_partials
        ),
    });
    findings.push(ReportFinding {
        category: "Harmonic Structure".into(),
        label: "Harmonic profile assessment".into(),
        value: sig.harmonic.harmonic_profile_summary.clone(),
        tag: EvidenceTag::Inferred,
        detail: format!(
            "Voiced frame fraction {:.0}% across active passages",
            sig.harmonic.voiced_frame_fraction * 100.0
        ),
    });
    findings.push(ReportFinding {
        category: "Spatial Relationships".into(),
        label: "DRR, distance & elevation cues".into(),
        value: format!(
            "DRR {:.1} dB · Est. dist {} · Est. height {}",
            sig.spatial.direct_to_reverberant_ratio_db,
            sig.spatial
                .estimated_mic_distance_ft
                .map(|d| format!("~{d:.1} ft"))
                .unwrap_or_else(|| "indeterminate".into()),
            sig.spatial
                .estimated_source_height_ft
                .map(|h| format!("~{h:.1} ft"))
                .unwrap_or_else(|| "indeterminate".into())
        ),
        tag: EvidenceTag::Inferred,
        detail: sig.spatial.spatial_assessment.clone(),
    });
    findings.push(ReportFinding {
        category: "Room Type & Materials".into(),
        label: "Acoustic room & boundary signature".into(),
        value: format!(
            "{} · {}",
            sig.room.inferred_room_type, sig.room.inferred_material_class
        ),
        tag: EvidenceTag::Inferred,
        detail: format!(
            "HF damping {:.1} dB · Early refl {:.1} dB · Eff. RT60 {}",
            sig.room.hf_damping_ratio_db,
            sig.room.early_reflection_energy_db,
            sig.room
                .estimated_rt60_s
                .map(|rt| format!("{rt:.2} s"))
                .unwrap_or_else(|| "dry".into())
        ),
    });
    findings.push(ReportFinding {
        category: "Microphone Signature".into(),
        label: "Transducer contour & SM7 audit".into(),
        value: sig.mic.inferred_mic_model.clone(),
        tag: EvidenceTag::Inferred,
        detail: format!(
            "Sub-55 Hz {:+.1} dB · 200 Hz {:+.1} dB · 3–6 kHz {:+.1} dB · >10 kHz {:+.1} dB · BW {:.0} Hz",
            sig.mic.sub_55hz_rolloff_db,
            sig.mic.low_mid_warmth_200hz_db,
            sig.mic.presence_3_to_6khz_db,
            sig.mic.hf_rolloff_above_10khz_db,
            sig.mic.effective_bandwidth_hz
        ),
    });
}

/// Strictly blind Before analysis: inspects ONLY `raw_samples` + `rate`.
pub fn analyze_before_blind(raw_samples: &[f32], rate: u32) -> Result<BeforeReport> {
    let m = measure_single_signal_blind(raw_samples, rate)?;

    let resolved_rt60_s = m.signatures.room.estimated_rt60_s.or(m.estimated_rt60_s);

    // Cautious inference of mic/room signature from raw input alone
    let mut sig_parts = Vec::new();
    if let Some(rt60) = resolved_rt60_s {
        if rt60 >= 0.45 {
            sig_parts.push(format!(
                "reverberant room signature (est. RT60 ~{rt60:.2} s)"
            ));
        } else if rt60 >= 0.18 {
            sig_parts.push(format!("small/treated room decay (est. RT60 ~{rt60:.2} s)"));
        } else {
            sig_parts.push(format!("close/dry capture (est. RT60 ~{rt60:.2} s)"));
        }
    } else {
        sig_parts.push("no measurable room decay tail detected".to_string());
    }
    if m.spectral_balance.low_band_dbfs - m.spectral_balance.mid_band_dbfs > 6.0 {
        sig_parts.push(
            "elevated low-frequency energy (possible proximity boost or room mode)".to_string(),
        );
    }
    if m.sample_rate > 16_000
        && m.spectral_balance.air_band_dbfs < m.spectral_balance.mid_band_dbfs - 22.0
    {
        sig_parts.push(
            "steep high-frequency rolloff (dynamic/ribbon mic or off-axis capture)".to_string(),
        );
    }
    let mic_room_signature = sig_parts.join("; ");

    let hum_text = match m.detected_mains_hum_hz {
        Some(hz) => format!("Detected stationary {hz:.0} Hz mains hum"),
        None => "No dominant stationary 50/60 Hz mains hum detected".to_string(),
    };
    let shimmer_inference = if m.upper_band_shimmer_index > 0.75
        && m.upper_band_phase_coherence < 0.25
    {
        "High upper-band amplitude modulation with low phase coherence (possible broadband hiss or shimmer)"
    } else if m.upper_band_phase_coherence >= 0.55 {
        "Coherent upper-band harmonic/sweep phase trajectory"
    } else {
        "Moderate upper-band modulation without anomalous phase dispersion"
    };

    let mut findings = vec![
        ReportFinding {
            category: "Noise Floor".into(),
            label: "Noise floor / SNR".into(),
            value: format!(
                "{:.1} dBFS (SNR {:.1} dB)",
                m.noise_floor_dbfs, m.estimated_snr_db
            ),
            tag: EvidenceTag::Measured,
            detail: format!("12th-percentile frame floor vs {:.1} dBFS RMS", m.rms_dbfs),
        },
        ReportFinding {
            category: "Hum & Stationary Noise".into(),
            label: "50 / 60 Hz & stationary floor".into(),
            value: format!(
                "50 Hz: {:.1} dBFS · 60 Hz: {:.1} dBFS",
                m.hum_50hz_db, m.hum_60hz_db
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Stationary power fraction {:.1}%",
                m.stationary_noise_ratio * 100.0
            ),
        },
        ReportFinding {
            category: "Hum & Stationary Noise".into(),
            label: "Mains hum assessment".into(),
            value: hum_text,
            tag: EvidenceTag::Inferred,
            detail: "Inferred from narrowband lower-quartile prominence against ±12 Hz flanks"
                .into(),
        },
        ReportFinding {
            category: "Spectral Balance".into(),
            label: "Centroid, tilt & bands".into(),
            value: format!(
                "Centroid {:.0} Hz · Tilt {:+.1} dB/oct",
                m.spectral_balance.centroid_hz, m.spectral_balance.tilt_db_per_oct
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Low {:.1} · Mid {:.1} · Presence {:.1} · Air {:.1} dBFS",
                m.spectral_balance.low_band_dbfs,
                m.spectral_balance.mid_band_dbfs,
                m.spectral_balance.presence_band_dbfs,
                m.spectral_balance.air_band_dbfs
            ),
        },
        ReportFinding {
            category: "Shimmer & Phase".into(),
            label: "4–16 kHz coherence & modulation".into(),
            value: format!(
                "Coherence {:.2} · Mod index {:.2}",
                m.upper_band_phase_coherence, m.upper_band_shimmer_index
            ),
            tag: EvidenceTag::Measured,
            detail: "Measured from 2nd-order STFT phase consistency and envelope variation".into(),
        },
        ReportFinding {
            category: "Shimmer & Phase".into(),
            label: "Upper-band stability".into(),
            value: shimmer_inference.into(),
            tag: EvidenceTag::Inferred,
            detail: "Cautious interpretation from 4–16 kHz phase/modulation metrics".into(),
        },
        ReportFinding {
            category: "DC & Clipping".into(),
            label: "DC offset & full-scale clips".into(),
            value: format!(
                "DC {:+.5} ({:.1} dBFS) · Clips: {}",
                m.dc_offset, m.dc_offset_dbfs, m.clipped_samples
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Sample peak {:.2} dBFS · True peak {:.2} dBTP",
                m.sample_peak_dbfs, m.true_peak_dbtp
            ),
        },
        ReportFinding {
            category: "Dynamic Range".into(),
            label: "Loudness, range & crest".into(),
            value: format!(
                "{:.1} LUFS · DR {:.1} dB · Crest {:.1} dB",
                m.integrated_lufs, m.dynamic_range_db, m.crest_factor_db
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Dropouts: {} · Click impulses: {}",
                m.dropout_count, m.click_count
            ),
        },
        ReportFinding {
            category: "Mic & Room Signature".into(),
            label: "Acoustic capture estimate".into(),
            value: mic_room_signature.clone(),
            tag: EvidenceTag::Inferred,
            detail: "Cautious blind inference from raw envelope decay and spectral tilt".into(),
        },
        ReportFinding {
            category: "Energy Conservation".into(),
            label: "Parseval FFT diagnostic".into(),
            value: if m.parseval_verified {
                format!("PASS (max rel err {:.2e})", m.parseval_max_rel_err)
            } else {
                format!("CHECK ({:.2e})", m.parseval_max_rel_err)
            },
            tag: EvidenceTag::Measured,
            detail: "Diagnostic check only; audio samples are never modified".into(),
        },
    ];
    append_blind_signature_findings(&mut findings, &m.signatures);

    Ok(BeforeReport {
        blind_scope: "raw_input_only".into(),
        sample_rate: m.sample_rate,
        samples: m.samples,
        duration_s: m.duration_s,
        rms_dbfs: m.rms_dbfs,
        sample_peak_dbfs: m.sample_peak_dbfs,
        true_peak_dbtp: m.true_peak_dbtp,
        integrated_lufs: m.integrated_lufs,
        noise_floor_dbfs: m.noise_floor_dbfs,
        estimated_snr_db: m.estimated_snr_db,
        dynamic_range_db: m.dynamic_range_db,
        crest_factor_db: m.crest_factor_db,
        dc_offset: m.dc_offset,
        dc_offset_dbfs: m.dc_offset_dbfs,
        dc_present: m.dc_present,
        clipped_samples: m.clipped_samples,
        clipping_present: m.clipping_present,
        hum_50hz_db: m.hum_50hz_db,
        hum_60hz_db: m.hum_60hz_db,
        detected_mains_hum_hz: m.detected_mains_hum_hz,
        stationary_noise_ratio: m.stationary_noise_ratio,
        spectral_balance: m.spectral_balance,
        third_octave_dbfs: m.third_octave_dbfs,
        body_100hz_prominence_db: m.body_100hz_prominence_db,
        body_200hz_prominence_db: m.body_200hz_prominence_db,
        upper_band_shimmer_index: m.upper_band_shimmer_index,
        upper_band_phase_coherence: m.upper_band_phase_coherence,
        dropout_count: m.dropout_count,
        click_count: m.click_count,
        estimated_rt60_s: resolved_rt60_s,
        mic_room_signature,
        signatures: m.signatures,
        parseval_verified: m.parseval_verified,
        parseval_max_rel_err: m.parseval_max_rel_err,
        findings,
    })
}

/// Strictly blind After analysis: inspects ONLY `final_samples` + `rate`.
/// Has zero access to `BeforeReport` or raw input audio.
pub fn analyze_after_blind(final_samples: &[f32], rate: u32) -> Result<AfterReport> {
    let m = measure_single_signal_blind(final_samples, rate)?;

    let body_resonance_visible =
        m.body_100hz_prominence_db >= 0.6 || m.body_200hz_prominence_db >= 0.45;

    let mut defects = Vec::new();
    if m.dc_present {
        defects.push(format!("DC offset ({:+.4})", m.dc_offset));
    }
    if m.clipping_present {
        defects.push(format!("clipping ({} samples)", m.clipped_samples));
    }
    if let Some(hz) = m.detected_mains_hum_hz {
        defects.push(format!("{hz:.0} Hz mains hum"));
    }
    if m.dropout_count > 0 {
        defects.push(format!("{} dropout(s)", m.dropout_count));
    }
    if m.click_count > 0 {
        defects.push(format!("{} click transient(s)", m.click_count));
    }
    let defects_summary = if defects.is_empty() {
        "None detected (0 clips, 0 dropouts, 0 clicks, no DC, no mains hum)".to_string()
    } else {
        defects.join("; ")
    };

    let body_inference = if body_resonance_visible {
        format!(
            "Body-resonance contour visible (100 Hz {:+.2} dB, 200 Hz {:+.2} dB vs flanking bands)",
            m.body_100hz_prominence_db, m.body_200hz_prominence_db
        )
    } else {
        "No prominent 100/200 Hz body-resonance peaks above flanking bands".to_string()
    };

    let resolved_rt60_s = m.signatures.room.estimated_rt60_s.or(m.estimated_rt60_s);
    let room_tail_text = match resolved_rt60_s {
        Some(rt60) => format!(
            "Est. RT60 {rt60:.2} s · End tail {:.1} dBFS",
            m.tail_decay_dbfs
        ),
        None => format!(
            "Dry / damped tail · End level {:.1} dBFS",
            m.tail_decay_dbfs
        ),
    };

    let mut findings = vec![
        ReportFinding {
            category: "Residual Noise".into(),
            label: "Noise floor / SNR".into(),
            value: format!(
                "{:.1} dBFS (SNR {:.1} dB)",
                m.noise_floor_dbfs, m.estimated_snr_db
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Final RMS {:.1} dBFS · Stationary fraction {:.1}%",
                m.rms_dbfs,
                m.stationary_noise_ratio * 100.0
            ),
        },
        ReportFinding {
            category: "Loudness & True Peak".into(),
            label: "BS.1770 LUFS & 4× True Peak".into(),
            value: format!(
                "{:.2} LUFS · {:.2} dBTP",
                m.integrated_lufs, m.true_peak_dbtp
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Sample peak {:.2} dBFS · DR {:.1} dB · Crest {:.1} dB",
                m.sample_peak_dbfs, m.dynamic_range_db, m.crest_factor_db
            ),
        },
        ReportFinding {
            category: "Spectral Balance".into(),
            label: "Centroid, tilt & bands".into(),
            value: format!(
                "Centroid {:.0} Hz · Tilt {:+.1} dB/oct",
                m.spectral_balance.centroid_hz, m.spectral_balance.tilt_db_per_oct
            ),
            tag: EvidenceTag::Measured,
            detail: format!(
                "Low {:.1} · Mid {:.1} · Presence {:.1} · Air {:.1} dBFS",
                m.spectral_balance.low_band_dbfs,
                m.spectral_balance.mid_band_dbfs,
                m.spectral_balance.presence_band_dbfs,
                m.spectral_balance.air_band_dbfs
            ),
        },
        ReportFinding {
            category: "Defect Audit".into(),
            label: "DC, clips, hum, dropouts, clicks".into(),
            value: defects_summary.clone(),
            tag: EvidenceTag::Measured,
            detail: format!(
                "DC {:+.5} · 50 Hz {:.1} dBFS · 60 Hz {:.1} dBFS",
                m.dc_offset, m.hum_50hz_db, m.hum_60hz_db
            ),
        },
        ReportFinding {
            category: "Body Resonance".into(),
            label: "100 / 200 Hz band prominence".into(),
            value: format!(
                "100 Hz: {:+.2} dB · 200 Hz: {:+.2} dB",
                m.body_100hz_prominence_db, m.body_200hz_prominence_db
            ),
            tag: EvidenceTag::Measured,
            detail: "Measured strictly on final export against flanking 1/3-octave bands".into(),
        },
        ReportFinding {
            category: "Body Resonance".into(),
            label: "Body contribution assessment".into(),
            value: body_inference,
            tag: EvidenceTag::Inferred,
            detail: "Blind inference from final 1/3-octave contour".into(),
        },
        ReportFinding {
            category: "Room Tail".into(),
            label: "Decay & tail envelope".into(),
            value: room_tail_text,
            tag: if resolved_rt60_s.is_some() {
                EvidenceTag::Inferred
            } else {
                EvidenceTag::Measured
            },
            detail: "Estimated from final-export decay curve and last-5% tail floor".into(),
        },
        ReportFinding {
            category: "Shimmer & Phase".into(),
            label: "4–16 kHz coherence & modulation".into(),
            value: format!(
                "Coherence {:.2} · Mod index {:.2}",
                m.upper_band_phase_coherence, m.upper_band_shimmer_index
            ),
            tag: EvidenceTag::Measured,
            detail: "Measured strictly on final export upper band".into(),
        },
        ReportFinding {
            category: "Energy Conservation".into(),
            label: "Parseval FFT diagnostic".into(),
            value: if m.parseval_verified {
                format!("PASS (max rel err {:.2e})", m.parseval_max_rel_err)
            } else {
                format!("CHECK ({:.2e})", m.parseval_max_rel_err)
            },
            tag: EvidenceTag::Measured,
            detail: "Diagnostic check only; audio samples are never modified".into(),
        },
    ];
    append_blind_signature_findings(&mut findings, &m.signatures);

    Ok(AfterReport {
        blind_scope: "final_export_only".into(),
        sample_rate: m.sample_rate,
        samples: m.samples,
        duration_s: m.duration_s,
        rms_dbfs: m.rms_dbfs,
        sample_peak_dbfs: m.sample_peak_dbfs,
        true_peak_dbtp: m.true_peak_dbtp,
        integrated_lufs: m.integrated_lufs,
        residual_noise_dbfs: m.noise_floor_dbfs,
        estimated_snr_db: m.estimated_snr_db,
        dynamic_range_db: m.dynamic_range_db,
        crest_factor_db: m.crest_factor_db,
        dc_offset: m.dc_offset,
        dc_offset_dbfs: m.dc_offset_dbfs,
        dc_present: m.dc_present,
        clipped_samples: m.clipped_samples,
        clipping_present: m.clipping_present,
        hum_50hz_db: m.hum_50hz_db,
        hum_60hz_db: m.hum_60hz_db,
        detected_mains_hum_hz: m.detected_mains_hum_hz,
        stationary_noise_ratio: m.stationary_noise_ratio,
        spectral_balance: m.spectral_balance,
        third_octave_dbfs: m.third_octave_dbfs,
        body_100hz_prominence_db: m.body_100hz_prominence_db,
        body_200hz_prominence_db: m.body_200hz_prominence_db,
        body_resonance_visible,
        upper_band_shimmer_index: m.upper_band_shimmer_index,
        upper_band_phase_coherence: m.upper_band_phase_coherence,
        dropout_count: m.dropout_count,
        click_count: m.click_count,
        room_tail_rt60_s: resolved_rt60_s,
        tail_decay_dbfs: m.tail_decay_dbfs,
        defects_summary,
        signatures: m.signatures,
        parseval_verified: m.parseval_verified,
        parseval_max_rel_err: m.parseval_max_rel_err,
        findings,
    })
}

mod comparison_and_verify;
pub use self::comparison_and_verify::{
    build_comparison_summary, verify_solo_instrument_signatures,
};

#[cfg(test)]
mod tests;
