//! Manifest-driven recorded-source qualification runner and independent Rust scorer.
//!
//! Enforces strict separation between:
//! - Catalog presence & renderer class
//! - Synthetic engineering controls vs real recorded performances
//! - Technical contract gates vs musical targets vs human listening review (`NOT RUN`)
//! - Missing local recording assets (`BLOCKED`, never silently substituted)

use crate::{
    digest,
    pipeline::{self, PostDryPipelineConfig},
    qa,
    region_edit::{self, DryRegionEdit, RegionFixAction},
    reperform::{self, EvidenceStatus, Performance, VoicingControls},
    studio_catalog::{self, mic_catalog, surface_catalog, SourceEntry},
    write_wav, Result,
};
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::TAU,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct QualificationManifest {
    pub schema_version: String,
    pub manifest_version: String,
    pub baseline_commit: String,
    pub cases: Vec<FixtureCase>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FixtureCase {
    pub case_id: String,
    pub source_catalog_id: String,
    pub display_family: String,
    pub provenance_class: String,
    pub partition: String,
    pub performance_group: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub dataset: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub asset_identifier: Option<String>,
    #[serde(default)]
    pub attribution: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub performer_identity: Option<String>,
    #[serde(default)]
    pub release_identifier: Option<String>,
    #[serde(default)]
    pub publisher_checksum: Option<String>,
    #[serde(default)]
    pub conversion_lineage: Option<String>,
    #[serde(default)]
    pub annotation_reference: Option<String>,
    #[serde(default)]
    pub annotation_sha256: Option<String>,
    #[serde(default)]
    pub upstream_original_sha256: Option<String>,
    #[serde(default)]
    pub local_wav_env_var: Option<String>,
    #[serde(default)]
    pub local_wav_path: Option<String>,
    #[serde(default)]
    pub expected_wav_sha256: Option<String>,
    #[serde(default)]
    pub expected_sample_rate: Option<u32>,
    #[serde(default)]
    pub expected_channels: Option<u16>,
    #[serde(default)]
    pub expected_frame_count: Option<usize>,
    #[serde(default)]
    pub recording_specific_diagnostic_windows_s: Vec<[f64; 2]>,
    #[serde(default)]
    pub required_application_surfaces: Vec<String>,
    #[serde(default)]
    pub expected_events: Vec<ExpectedEvent>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ExpectedEvent {
    pub kind: String,
    pub onset_s: f64,
    pub offset_s: f64,
    #[serde(default)]
    pub hz: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QualificationCriteria {
    pub schema_version: String,
    pub criteria_version: String,
    pub frozen_date: String,
    pub baseline_commit: String,
    pub policy: String,
    pub technical_gates: TechnicalGateCriteria,
    pub musical_targets: MusicalTargetCriteria,
    pub status_rules: StatusRulesCriteria,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TechnicalGateCriteria {
    pub require_original_sha256_unchanged: bool,
    pub require_source_free_cue_roundtrip: bool,
    pub require_deterministic_repeat_render: bool,
    pub require_all_samples_finite: bool,
    pub max_abs_sample_headroom: f64,
    pub require_exact_frame_count_preservation: bool,
    pub min_non_silent_rms: f64,
    pub require_stage2_to_5_identity_bypass: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MusicalTargetCriteria {
    pub pitched_notes: PitchedNoteCriteria,
    pub continuous_voiced_pitch: ContinuousVoicedPitchCriteria,
    pub unpitched_hits: UnpitchedHitCriteria,
    pub false_voicing: FalseVoicingCriteria,
    pub prohibited_scorer_transforms: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PitchedNoteCriteria {
    pub min_precision: f64,
    pub min_recall: f64,
    pub onset_tolerance_ms: f64,
    pub pitch_tolerance_cents: f64,
    pub offset_tolerance_min_ms: f64,
    pub offset_tolerance_duration_fraction: f64,
    pub allow_octave_folding: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContinuousVoicedPitchCriteria {
    pub min_frame_accuracy_within_cents: f64,
    pub pitch_tolerance_cents: f64,
    pub max_raw_octave_error_rate: f64,
    pub count_unresolved_as_incorrect: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UnpitchedHitCriteria {
    pub min_precision: f64,
    pub min_recall: f64,
    pub onset_tolerance_ms: f64,
    pub include_ghost_notes_in_denominator: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FalseVoicingCriteria {
    pub max_false_voicing_unvoiced_rate: f64,
    pub max_false_voicing_silent_rate: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusRulesCriteria {
    pub missing_local_recording: String,
    pub unimplemented_claimed_capability: String,
    pub inapplicable_metric_with_predeclared_reason: String,
    pub unperformed_human_listening: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CaseQualificationResult {
    pub case_id: String,
    pub source_catalog_id: String,
    pub display_family: String,
    pub provenance_class: String,
    pub partition: String,
    pub analyzer_used: String,
    pub renderer_model_id: String,
    pub asset_provenance_status: String,
    pub technical_status: String,
    pub musical_status: String,
    pub application_surface_status: String,
    pub human_review_status: String,
    pub overall_automated_status: String,
    pub detail: String,
    pub sample_rate: Option<u32>,
    pub frame_count: Option<usize>,
    pub original_sha256: Option<String>,
    pub cue_packet_sha256: Option<String>,
    pub dry_output_sha256: Option<String>,
    pub pitched_precision: Option<f64>,
    pub pitched_recall: Option<f64>,
    pub pitched_offset_precision: Option<f64>,
    pub pitched_offset_recall: Option<f64>,
    pub continuous_pitch_frame_accuracy: Option<f64>,
    pub continuous_pitch_octave_error_rate: Option<f64>,
    pub unpitched_precision: Option<f64>,
    pub unpitched_recall: Option<f64>,
    pub false_voicing_unvoiced_rate: Option<f64>,
    pub false_voicing_silent_rate: Option<f64>,
    #[serde(default)]
    pub executed_application_surfaces: Vec<String>,
    #[serde(default)]
    pub unverified_application_surfaces: Vec<String>,
    pub artifacts_dir: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct QualificationRunReport {
    pub schema_version: String,
    pub manifest_version: String,
    pub criteria_version: String,
    pub total_cases: usize,
    pub pass_count: usize,
    pub fail_count: usize,
    pub blocked_count: usize,
    pub not_run_count: usize,
    pub all_required_automated_passed: bool,
    pub human_review_status: String,
    pub cases: Vec<CaseQualificationResult>,
}

fn find_catalog_source<'a>(
    sources: &'a [SourceEntry],
    id: &str,
) -> Option<(usize, &'a SourceEntry)> {
    sources.iter().enumerate().find(|(_, s)| s.id == id)
}

/// Deterministic built-in synthetic engineering controls (never substitute for real recordings).
fn synthesize_builtin_control(
    asset_id: &str,
    sample_rate: u32,
    frame_count: usize,
) -> Option<Vec<f32>> {
    let fs = f64::from(sample_rate);
    match asset_id {
        "builtin:ctrl_guitar_plucked_arpeggio" => {
            let notes: [(f64, f64, f64); 4] = [
                (0.15, 0.65, 196.0),
                (0.70, 1.20, 246.94),
                (1.25, 1.75, 293.66),
                (1.80, 2.40, 392.0),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset;
                    let lt = offset as f64 / fs;
                    let attack = (lt / 0.008).min(1.0);
                    let decay = (-lt / 0.35).exp();
                    let rel = if i + 480 > end {
                        (end - i) as f64 / 480.0
                    } else {
                        1.0
                    };
                    let val = 0.28
                        * attack
                        * decay
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.48 * (TAU * 2.0 * hz * lt).sin()
                            + 0.22 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_bass_low_register" => {
            let notes: [(f64, f64, f64); 2] = [(0.15, 0.90, 41.20), (1.00, 1.75, 55.0)];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let lt = offset as f64 / fs;
                    let env = (lt / 0.012).min(1.0) * (-lt / 0.55).exp();
                    let val =
                        0.35 * env * ((TAU * hz * lt).sin() + 0.35 * (TAU * 2.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_vocal_sustained_vowel" => {
            let notes: [(f64, f64, f64); 2] = [(0.15, 0.95, 440.0), (1.05, 1.85, 523.25)];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset;
                    let lt = offset as f64 / fs;
                    let attack = (lt / 0.03).min(1.0);
                    let rel = if i + 960 > end {
                        (end - i) as f64 / 960.0
                    } else {
                        1.0
                    };
                    let val = 0.28
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.42 * (TAU * 2.0 * hz * lt).sin()
                            + 0.18 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_unpitched_percussion_clicks" => {
            let onsets = [0.20_f64, 0.70, 1.20];
            let mut out = vec![0.0_f32; frame_count];
            let mut rng = 0x517c_c1b7_2722_0a95_u64;
            for onset in onsets {
                let start = (onset * fs).round() as usize;
                let len = (0.08 * fs).round() as usize;
                let end = (start + len).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let lt = offset as f64 / fs;
                    rng = rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let u = ((rng >> 32) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;
                    *sample += (0.45 * (-lt / 0.015).exp() * u) as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_true_silence" => Some(vec![0.0_f32; frame_count]),
        "builtin:ctrl_guitar_semitone_legato" => {
            // Contiguous 1-semitone legato fretted phrase (E4 -> F4 -> F#4 -> G4) with no silent gaps
            let notes: [(f64, f64, f64); 4] = [
                (0.15, 0.55, 329.63),
                (0.55, 0.95, 349.23),
                (0.95, 1.35, 369.99),
                (1.35, 1.85, 392.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            let mut phase = 0.0_f64;
            for (i, slot) in out.iter_mut().enumerate() {
                let t = i as f64 / fs;
                if let Some(&(onset, offset, hz)) =
                    notes.iter().find(|&&(on, off, _)| t >= on && t < off)
                {
                    let lt = t - onset;
                    let rem = offset - t;
                    let attack = if (onset - 0.15).abs() < 1e-6 {
                        (lt / 0.008).min(1.0)
                    } else {
                        0.82 + 0.18 * (lt / 0.010).min(1.0)
                    };
                    let decay = (-lt / 0.45).exp();
                    let rel = if (offset - 1.85).abs() < 1e-6 && rem < 0.015 {
                        (rem / 0.015).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    phase += TAU * hz / fs;
                    let val = 0.27
                        * attack
                        * decay
                        * rel
                        * (phase.sin()
                            + 0.46 * (2.0 * phase).sin()
                            + 0.24 * (3.0 * phase).sin()
                            + 0.12 * (4.0 * phase).sin());
                    *slot = val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_bowed_cello_sustained" => {
            // Open-string bowed cello phrase (G2 98.00 Hz, D3 146.83 Hz, A3 220.00 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.80, 98.00),
                (0.90, 1.55, 146.83),
                (1.65, 2.30, 220.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.035).min(1.0);
                    let rel = if i + 1200 > end {
                        (end - i) as f64 / 1200.0
                    } else {
                        1.0
                    };
                    let val = 0.26
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.52 * (TAU * 2.0 * hz * lt).sin()
                            + 0.31 * (TAU * 3.0 * hz * lt).sin()
                            + 0.18 * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_woodwind_flute_sustained" => {
            // Concert flute sustained phrase (C5 523.25 Hz, D5 587.33 Hz, E5 659.25 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.75, 523.25),
                (0.85, 1.45, 587.33),
                (1.55, 2.15, 659.25),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.025).min(1.0);
                    let rel = if i + 960 > end {
                        (end - i) as f64 / 960.0
                    } else {
                        1.0
                    };
                    let val = 0.27
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.28 * (TAU * 2.0 * hz * lt).sin()
                            + 0.11 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_brass_tuba_low_register" => {
            // Low brass sustained phrase (D1 36.71 Hz, F1 43.65 Hz, Bb1 58.27 Hz) below 75 Hz guitar floor
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.85, 36.71),
                (0.95, 1.65, 43.65),
                (1.75, 2.45, 58.27),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.030).min(1.0);
                    let rel = if i + 1200 > end {
                        (end - i) as f64 / 1200.0
                    } else {
                        1.0
                    };
                    let val = 0.30
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.55 * (TAU * 2.0 * hz * lt).sin()
                            + 0.32 * (TAU * 3.0 * hz * lt).sin()
                            + 0.16 * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_woodwind_piccolo_high_register" => {
            // High woodwind sustained phrase (G6 1567.98 Hz, C7 2093.00 Hz, E7 2637.02 Hz) above 1400 Hz guitar ceiling
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.75, 1567.98),
                (0.85, 1.45, 2093.00),
                (1.55, 2.15, 2637.02),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.015).min(1.0);
                    let rel = if i + 720 > end {
                        (end - i) as f64 / 720.0
                    } else {
                        1.0
                    };
                    let val = 0.27
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.24 * (TAU * 2.0 * hz * lt).sin()
                            + 0.09 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_percussion_vibraphone_pitched" => {
            // Tuned mallet percussion strikes (C4 261.63 Hz, E4 329.63 Hz, G4 392.00 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.80, 261.63),
                (0.90, 1.55, 329.63),
                (1.65, 2.30, 392.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = (onset * fs).round() as usize;
                let end = ((offset * fs).round() as usize).min(frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.004).min(1.0);
                    let decay = (-lt / 0.55).exp();
                    let rel = if i + 720 > end {
                        (end - i) as f64 / 720.0
                    } else {
                        1.0
                    };
                    // Vibraphone bar fundamental + 4f tuned overtone
                    let val = 0.30
                        * attack
                        * decay
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.28 * (-lt / 0.18).exp() * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn cents_diff(a_hz: f64, b_hz: f64) -> f64 {
    if a_hz <= 0.0 || b_hz <= 0.0 {
        return f64::INFINITY;
    }
    1200.0 * (a_hz / b_hz).log2().abs()
}

/// Independent YIN-style CMNDF frame pitch estimator operating strictly on rendered audio.
/// Performs no octave folding, no pitch correction, and no DTW.
fn estimate_audio_frame_f0_hz(frame: &[f32], rate: u32, min_hz: f64, max_hz: f64) -> Option<f64> {
    let n = frame.len();
    let half = n / 2;
    if n < 64 || half < 32 || rate == 0 {
        return None;
    }
    let rms = (frame
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / n as f64)
        .sqrt();
    if rms < 5e-3 {
        return None;
    }
    // YIN integrates diff[tau] over `frame[..half]`. If `frame[..half]` is pre-onset silence while
    // a note enters in `frame[half..n]`, `diff[1..k]` is identically 0.0 and would hallucinate
    // high-frequency pitch before physical note onset. Require active energy in the reference half.
    let rms_half = (frame[..half]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / half as f64)
        .sqrt();
    if rms_half < 5e-3 {
        return None;
    }

    let fs = f64::from(rate);
    let min_lag = ((fs / max_hz).floor() as usize).max(2);
    let max_lag = ((fs / min_hz).ceil() as usize).min(half.saturating_sub(1));
    if min_lag >= max_lag {
        return None;
    }

    let mut diff = vec![0.0_f64; max_lag + 1];
    for tau in 1..=max_lag {
        let mut sum = 0.0_f64;
        for i in 0..half {
            let d = f64::from(frame[i]) - f64::from(frame[i + tau]);
            sum += d * d;
        }
        diff[tau] = sum;
    }

    let mut cmndf = vec![1.0_f64; max_lag + 1];
    let mut running = 0.0_f64;
    for tau in 1..=max_lag {
        running += diff[tau];
        cmndf[tau] = if running > 1e-18 {
            diff[tau] * (tau as f64) / running
        } else {
            1.0
        };
    }

    let threshold = 0.22;
    let mut best_tau: Option<usize> = None;
    let mut tau = min_lag;
    while tau <= max_lag {
        if cmndf[tau] < threshold {
            while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                tau += 1;
            }
            best_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    let tau0 = best_tau?;
    let refined = if tau0 > min_lag && tau0 < max_lag {
        let y0 = cmndf[tau0 - 1];
        let y1 = cmndf[tau0];
        let y2 = cmndf[tau0 + 1];
        let denom = y0 - 2.0 * y1 + y2;
        if denom.abs() > 1e-12 {
            (tau0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            tau0 as f64
        }
    } else {
        tau0 as f64
    };
    if refined <= 0.0 {
        return None;
    }
    Some(fs / refined)
}

#[derive(Clone, Debug)]
struct DetectedAudioNote {
    start_s: f64,
    end_s: f64,
    median_hz: f64,
}

fn compute_audio_pitch_frames_with_bounds(
    dry: &[f32],
    rate: u32,
    win_ms: usize,
    min_hz: f64,
    max_hz: f64,
) -> Vec<(f64, Option<f64>)> {
    let hop = ((rate as usize) / 100).max(1); // 10 ms hop
    let win = ((rate as usize) * win_ms / 1000).max(256);
    let mut frames = Vec::new();
    let mut pos = 0usize;
    while pos + win <= dry.len() {
        let center_s = (pos + win / 2) as f64 / f64::from(rate);
        let f0 = estimate_audio_frame_f0_hz(&dry[pos..pos + win], rate, min_hz, max_hz);
        frames.push((center_s, f0));
        pos += hop;
    }
    frames
}

#[cfg(test)]
fn compute_audio_pitch_frames(dry: &[f32], rate: u32) -> Vec<(f64, Option<f64>)> {
    compute_audio_pitch_frames_with_bounds(dry, rate, 60, 32.0, 2000.0)
}

/// Independent capability-aware YIN frame pitch stream on rendered `dry` audio.
/// Preserves the exact 60 ms (`32–2000 Hz`) window for standard mid-register capabilities
/// (including `GuitarPitched` and `SoloVoice`), while extending to an 85 ms window (`26 Hz` floor)
/// and/or `4300 Hz` ceiling when the capability covers sub-35 Hz or >2000 Hz fundamentals.
fn compute_audio_pitch_frames_for_capability(
    dry: &[f32],
    rate: u32,
    source_cap: reperform::SourceAnalysisCapability,
) -> Vec<(f64, Option<f64>)> {
    let (win_ms, min_hz, max_hz) = match source_cap.f0_bounds_hz() {
        Some((floor, ceil)) => {
            let need_deep_win = floor < 35.0;
            let win_ms = if need_deep_win { 85 } else { 60 };
            let min_hz = if need_deep_win { 26.0 } else { 32.0 };
            let max_hz = if ceil > 2000.0 { 4300.0 } else { 2000.0 };
            (win_ms, min_hz, max_hz)
        }
        None => (60, 32.0, 2000.0),
    };
    compute_audio_pitch_frames_with_bounds(dry, rate, win_ms, min_hz, max_hz)
}

/// Segment independent monophonic pitched events directly from rendered dry audio (no cue trust).
///
/// Scope limitation: this detector tracks a single dominant F0 per frame via YIN CMNDF and
/// segments non-overlapping monophonic note plateaus (splitting on >= 20 ms unvoiced gaps or
/// sustained > 80-cent pitch steps so 1-semitone 100-cent legato transitions separate cleanly).
/// Simultaneous polyphonic chords/dyads are NOT multi-pitch decomposed here.
fn detect_audio_pitched_events(frames: &[(f64, Option<f64>)]) -> Vec<DetectedAudioNote> {
    let mut events = Vec::new();
    let mut cur_start: Option<f64> = None;
    let mut cur_end = 0.0_f64;
    let mut cur_hz: Vec<f64> = Vec::new();
    let mut gap_frames = 0usize;

    let flush = |events: &mut Vec<DetectedAudioNote>,
                 start: &mut Option<f64>,
                 end: f64,
                 hzs: &mut Vec<f64>| {
        if let Some(s) = start.take() {
            if hzs.len() >= 3 && (end - s) >= 0.03 {
                hzs.sort_by(|a, b| a.total_cmp(b));
                let med = hzs[hzs.len() / 2];
                events.push(DetectedAudioNote {
                    start_s: s,
                    end_s: end,
                    median_hz: med,
                });
            }
            hzs.clear();
        }
    };

    for (idx, &(t, f0_opt)) in frames.iter().enumerate() {
        match f0_opt {
            Some(hz) => {
                if cur_start.is_some() && !cur_hz.is_empty() {
                    let mut tmp = cur_hz.clone();
                    tmp.sort_by(|a, b| a.total_cmp(b));
                    let med = tmp[tmp.len() / 2];
                    let step = cents_diff(hz, med);
                    let sustained_semitone_step = step > 80.0
                        && frames
                            .get(idx + 1)
                            .and_then(|&(_, next_opt)| next_opt)
                            .is_some_and(|next_hz| {
                                cents_diff(next_hz, med) > 80.0 && cents_diff(next_hz, hz) <= 45.0
                            });
                    if step > 120.0 || sustained_semitone_step {
                        flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
                    }
                }
                if cur_start.is_none() {
                    // Center of 60ms window is ~25-30ms after physical onset; step back 20ms for onset estimate
                    cur_start = Some((t - 0.020).max(0.0));
                }
                cur_end = t + 0.020;
                cur_hz.push(hz);
                gap_frames = 0;
            }
            None => {
                if cur_start.is_some() {
                    gap_frames += 1;
                    if gap_frames >= 2 {
                        flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
                        gap_frames = 0;
                    }
                }
            }
        }
    }
    flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
    events
}

/// Independent one-to-one monophonic pitched event matcher operating on generated `dry_a` audio
/// (no octave folding, no DTW, no cue-only shortcut). Simultaneous chordal/polyphonic notes
/// are not multi-pitch evaluated; simultaneous expected notes cannot both match a single
/// monophonic frame stream and will report reduced recall until polyphonic scoring exists.
fn score_pitched_events_from_audio(
    expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
    criteria: &PitchedNoteCriteria,
) -> (f64, f64, f64, f64) {
    let detected = detect_audio_pitched_events(frames);
    if expected.is_empty() && detected.is_empty() {
        return (1.0, 1.0, 1.0, 1.0);
    }
    if expected.is_empty() {
        return (0.0, 1.0, 0.0, 1.0);
    }
    if detected.is_empty() {
        return (1.0, 0.0, 1.0, 0.0);
    }

    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used_cand = vec![false; detected.len()];
    let mut matched_onset = 0usize;
    let mut matched_offset = 0usize;

    for exp in expected {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let mut best: Option<(usize, f64)> = None;
        for (idx, note) in detected.iter().enumerate() {
            if used_cand[idx] {
                continue;
            }
            let onset_err = (note.start_s - exp.onset_s).abs();
            if onset_err > onset_tol_s {
                continue;
            }
            let cents = cents_diff(note.median_hz, exp_hz);
            if cents <= criteria.pitch_tolerance_cents {
                let cost = onset_err * 1000.0 + cents;
                if best.is_none_or(|(_, c)| cost < c) {
                    best = Some((idx, cost));
                }
            }
        }
        if let Some((idx, _)) = best {
            used_cand[idx] = true;
            matched_onset += 1;
            let dur = (exp.offset_s - exp.onset_s).max(0.0);
            let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
                .max(dur * criteria.offset_tolerance_duration_fraction);
            if (detected[idx].end_s - exp.offset_s).abs() <= off_tol {
                matched_offset += 1;
            }
        }
    }

    let prec = matched_onset as f64 / detected.len() as f64;
    let rec = matched_onset as f64 / expected.len() as f64;
    let off_prec = matched_offset as f64 / detected.len() as f64;
    let off_rec = matched_offset as f64 / expected.len() as f64;
    (prec, rec, off_prec, off_rec)
}

/// Independent continuous voiced-pitch frame accuracy and raw octave-error rate on `dry_a`.
fn score_continuous_voiced_pitch(
    expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
    criteria: &ContinuousVoicedPitchCriteria,
) -> Option<(f64, f64)> {
    let mut total = 0usize;
    let mut accurate = 0usize;
    let mut octave_errors = 0usize;

    for exp in expected {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let dur = (exp.offset_s - exp.onset_s).max(0.0);
        let margin = (dur * 0.12).min(0.035);
        let lo = exp.onset_s + margin;
        let hi = exp.offset_s - margin;
        if hi <= lo {
            continue;
        }
        for &(t, f0_opt) in frames {
            if t < lo || t > hi {
                continue;
            }
            match f0_opt {
                Some(hz) => {
                    total += 1;
                    let cents = cents_diff(hz, exp_hz);
                    if cents <= criteria.pitch_tolerance_cents {
                        accurate += 1;
                    } else if cents_diff(hz, exp_hz * 2.0) <= criteria.pitch_tolerance_cents
                        || cents_diff(hz, exp_hz * 0.5) <= criteria.pitch_tolerance_cents
                    {
                        octave_errors += 1;
                    }
                }
                None => {
                    if criteria.count_unresolved_as_incorrect {
                        total += 1;
                    }
                }
            }
        }
    }
    if total == 0 {
        return None;
    }
    Some((
        accurate as f64 / total as f64,
        octave_errors as f64 / total as f64,
    ))
}

/// Independent false-voicing rate on frames outside all expected pitched intervals
/// (with a 60 ms acoustic decay guard after pitched offsets).
fn score_unvoiced_false_voicing_rate(
    pitched_expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
) -> Option<f64> {
    let mut unvoiced_total = 0usize;
    let mut false_voiced = 0usize;
    for &(t, f0_opt) in frames {
        let inside_pitched = pitched_expected
            .iter()
            .any(|e| t >= (e.onset_s - 0.030).max(0.0) && t <= e.offset_s + 0.065);
        if !inside_pitched {
            unvoiced_total += 1;
            if f0_opt.is_some() {
                false_voiced += 1;
            }
        }
    }
    if unvoiced_total == 0 {
        return None;
    }
    Some(false_voiced as f64 / unvoiced_total as f64)
}

/// Independent RMS-envelope transient detector for unpitched percussion scoring.
fn detect_energy_onsets_s(samples: &[f32], rate: u32) -> Vec<f64> {
    let hop = ((rate as usize) / 200).max(1); // 5 ms hop
    let win = hop * 2;
    let mut energies = Vec::new();
    let mut pos = 0usize;
    while pos + win <= samples.len() {
        let rms = (samples[pos..pos + win]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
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

fn score_unpitched_events(
    expected: &[&ExpectedEvent],
    dry: &[f32],
    rate: u32,
    criteria: &UnpitchedHitCriteria,
) -> (f64, f64) {
    let detected = detect_energy_onsets_s(dry, rate);
    if expected.is_empty() && detected.is_empty() {
        return (1.0, 1.0);
    }
    if expected.is_empty() {
        return (0.0, 1.0);
    }
    if detected.is_empty() {
        return (1.0, 0.0);
    }
    let tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used = vec![false; detected.len()];
    let mut matched = 0usize;
    for exp in expected {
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
    (
        matched as f64 / detected.len() as f64,
        matched as f64 / expected.len() as f64,
    )
}

fn resolve_local_wav_path(case: &FixtureCase) -> Option<PathBuf> {
    if let Some(env_var) = &case.local_wav_env_var {
        if let Some(val) = std::env::var_os(env_var) {
            let p = PathBuf::from(val);
            if !p.as_os_str().is_empty() {
                return Some(p);
            }
        }
    }
    case.local_wav_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn f32_slice_sha256(samples: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for &s in samples {
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    digest::sha256(&bytes)
}

pub fn run_qualification_campaign(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
) -> Result<QualificationRunReport> {
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let criteria: QualificationCriteria =
        serde_json::from_str(&std::fs::read_to_string(criteria_path)?)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    std::fs::create_dir_all(out_dir)?;

    let mut results = Vec::new();
    for case in &manifest.cases {
        if let Some(filter) = case_filter {
            if case.case_id != filter {
                continue;
            }
        }
        let res = evaluate_case(case, &criteria, &sources, &mics, &surfaces, out_dir)?;
        results.push(res);
    }

    if let Some(filter) = case_filter {
        if results.is_empty() {
            return Err(format!("Qualification case '{filter}' not found in manifest").into());
        }
    }

    let pass_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "PASS")
        .count();
    let fail_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "FAIL")
        .count();
    let blocked_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "BLOCKED")
        .count();
    let not_run_count = results
        .iter()
        .filter(|r| r.overall_automated_status == "NOT RUN")
        .count();

    let report = QualificationRunReport {
        schema_version: "1.0.0".to_string(),
        manifest_version: manifest.manifest_version,
        criteria_version: criteria.criteria_version,
        total_cases: results.len(),
        pass_count,
        fail_count,
        blocked_count,
        not_run_count,
        all_required_automated_passed: fail_count == 0
            && blocked_count == 0
            && not_run_count == 0
            && !results.is_empty(),
        human_review_status: "NOT RUN".to_string(),
        cases: results,
    };

    let report_path = out_dir.join("qualification-report.json");
    let mut report_json = serde_json::to_string_pretty(&report)?;
    report_json.push('\n');
    std::fs::write(&report_path, report_json)?;
    Ok(report)
}

fn evaluate_case(
    case: &FixtureCase,
    criteria: &QualificationCriteria,
    sources: &[SourceEntry],
    mics: &[studio_catalog::MicEntry],
    surfaces: &[studio_catalog::SurfaceEntry],
    out_dir: &Path,
) -> Result<CaseQualificationResult> {
    let Some((source_idx, source_entry)) = find_catalog_source(sources, &case.source_catalog_id)
    else {
        let unverified: Vec<String> = case
            .required_application_surfaces
            .iter()
            .filter(|s| s.as_str() != "cli")
            .cloned()
            .collect();
        let app_status = if unverified.is_empty() {
            "PASS"
        } else {
            "PARTIAL"
        };
        return Ok(CaseQualificationResult {
            case_id: case.case_id.clone(),
            source_catalog_id: case.source_catalog_id.clone(),
            display_family: case.display_family.clone(),
            provenance_class: case.provenance_class.clone(),
            partition: case.partition.clone(),
            analyzer_used: "none".to_string(),
            renderer_model_id: "unknown".to_string(),
            asset_provenance_status: "FAIL".to_string(),
            technical_status: "FAIL".to_string(),
            musical_status: "NOT RUN".to_string(),
            application_surface_status: app_status.to_string(),
            human_review_status: "NOT RUN".to_string(),
            overall_automated_status: "FAIL".to_string(),
            detail: format!(
                "Catalog ID '{}' not found in source catalog",
                case.source_catalog_id
            ),
            sample_rate: None,
            frame_count: None,
            original_sha256: None,
            cue_packet_sha256: None,
            dry_output_sha256: None,
            pitched_precision: None,
            pitched_recall: None,
            pitched_offset_precision: None,
            pitched_offset_recall: None,
            continuous_pitch_frame_accuracy: None,
            continuous_pitch_octave_error_rate: None,
            unpitched_precision: None,
            unpitched_recall: None,
            false_voicing_unvoiced_rate: None,
            false_voicing_silent_rate: None,
            executed_application_surfaces: vec!["cli".to_string()],
            unverified_application_surfaces: unverified,
            artifacts_dir: None,
        });
    };

    let (samples, rate, orig_sha_before, orig_file_path): (Vec<f32>, u32, String, Option<PathBuf>) =
        if case.provenance_class == "synthetic_control" {
            let asset_id = case.asset_identifier.as_deref().unwrap_or("");
            let rate = case.expected_sample_rate.unwrap_or(48_000);
            let frames = case.expected_frame_count.unwrap_or(rate as usize * 2);
            let Some(buf) = synthesize_builtin_control(asset_id, rate, frames) else {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!("Unknown built-in synthetic control '{asset_id}'"),
                ));
            };
            let sha = f32_slice_sha256(&buf);
            (buf, rate, sha, None)
        } else {
            // Real recording: NEVER silently substitute another file or synthetic control!
            let Some(wav_path) = resolve_local_wav_path(case) else {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Real recording asset not supplied locally (set {} or local_wav_path in manifest); synthetic fallback forbidden.",
                        case.local_wav_env_var.as_deref().unwrap_or("local_wav_path")
                    ),
                ));
            };
            if !wav_path.exists() {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Real recording asset missing on disk at '{}'; synthetic fallback forbidden.",
                        wav_path.display()
                    ),
                ));
            }
            let raw_bytes = std::fs::read(&wav_path)?;
            let actual_sha = digest::sha256(&raw_bytes);
            if let Some(expected_sha) = &case.expected_wav_sha256 {
                if !expected_sha.eq_ignore_ascii_case(&actual_sha) {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Original WAV SHA-256 mismatch for '{}': expected {}, got {}",
                            wav_path.display(),
                            expected_sha,
                            actual_sha
                        ),
                    ));
                }
            }
            let (spec, buf) = qa::read_audio(&wav_path)?;
            if spec.channels == 0 || !buf.len().is_multiple_of(usize::from(spec.channels)) {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Malformed WAV channel layout for '{}': channels={}, scalar_samples={}",
                        wav_path.display(),
                        spec.channels,
                        buf.len()
                    ),
                ));
            }
            let actual_frames = buf.len() / usize::from(spec.channels);
            if let Some(expected_ch) = case.expected_channels {
                if spec.channels != expected_ch {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Expected explicit {expected_ch}-channel WAV metadata, got {} channels; silent channel conversion forbidden.",
                            spec.channels
                        ),
                    ));
                }
            }
            // Audit F14: the current mono qualification engine unconditionally requires 1-channel input,
            // even when case metadata declares expected_channels == 2.
            if spec.channels != 1 {
                return Ok(blocked_case_result(
                    case,
                    source_entry,
                    format!(
                        "Mono qualification engine requires 1-channel WAV input, got {} channels (frames={}, expected_channels={:?}); silent stereo downmix or interleaved mono processing is forbidden.",
                        spec.channels,
                        actual_frames,
                        case.expected_channels
                    ),
                ));
            }
            if let Some(expected_sr) = case.expected_sample_rate {
                if spec.sample_rate != expected_sr {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Original WAV sample_rate mismatch for '{}': expected {} Hz, got {} Hz",
                            wav_path.display(),
                            expected_sr,
                            spec.sample_rate
                        ),
                    ));
                }
            }
            if let Some(expected_frames) = case.expected_frame_count {
                if actual_frames != expected_frames {
                    return Ok(blocked_case_result(
                        case,
                        source_entry,
                        format!(
                            "Original WAV frame_count mismatch for '{}': expected {} frames, got {} frames",
                            wav_path.display(),
                            expected_frames,
                            actual_frames
                        ),
                    ));
                }
            }
            (buf, spec.sample_rate, actual_sha, Some(wav_path))
        };

    // Audit H10: validate required capabilities against the source's implemented capability class.
    let source_cap = reperform::source_analysis_capability(source_entry);
    let unsupported_capabilities: Vec<String> = case
        .required_capabilities
        .iter()
        .filter(|req| !reperform::capability_supports_requirement(source_cap, req))
        .cloned()
        .collect();

    // Execute shared Rust source-aware analysis + dry synthesis
    let (cues, analyzer_used_label) = reperform::analyze_for_source(&samples, rate, source_entry)?;
    let cues_json = serde_json::to_string_pretty(&cues)?;
    let cue_sha = digest::sha256(cues_json.as_bytes());
    let voicing = VoicingControls::default();

    // Source-free round-trip render from serialized cues only
    let cues_reloaded: Performance = serde_json::from_str(&cues_json)?;
    let dry_a = cues_reloaded.synthesize_dry_for_source_with_voicing(source_entry, &voicing)?;
    let dry_b = cues_reloaded.synthesize_dry_for_source_with_voicing(source_entry, &voicing)?;

    // Technical gates
    let mut tech_failures = Vec::new();
    if !unsupported_capabilities.is_empty() {
        tech_failures.push(format!(
            "Unimplemented required capability(ies) for '{}' ({:?}): {} (policy: {})",
            source_entry.id,
            source_cap,
            unsupported_capabilities.join(", "),
            criteria.status_rules.unimplemented_claimed_capability
        ));
    }
    if criteria.technical_gates.require_original_sha256_unchanged {
        if let Some(ref p) = orig_file_path {
            let after_sha = digest::sha256(&std::fs::read(p)?);
            if after_sha != orig_sha_before {
                tech_failures
                    .push("Original file SHA-256 changed during analysis/render".to_string());
            }
        }
    }
    if criteria.technical_gates.require_deterministic_repeat_render && dry_a != dry_b {
        tech_failures
            .push("Repeated source-free dry renders were not sample-identical".to_string());
    }
    if criteria.technical_gates.require_all_samples_finite && dry_a.iter().any(|s| !s.is_finite()) {
        tech_failures.push("Dry output contains NaN or Inf sample".to_string());
    }
    let peak = dry_a
        .iter()
        .fold(0.0_f64, |acc, &s| acc.max(f64::from(s).abs()));
    if peak > criteria.technical_gates.max_abs_sample_headroom + 1e-6 {
        tech_failures.push(format!(
            "Dry peak {:.4} exceeds declared headroom {:.4}",
            peak, criteria.technical_gates.max_abs_sample_headroom
        ));
    }
    if criteria
        .technical_gates
        .require_exact_frame_count_preservation
        && dry_a.len() != samples.len()
    {
        tech_failures.push(format!(
            "Dry frame count {} != input frame count {}",
            dry_a.len(),
            samples.len()
        ));
    }
    let is_silence_case = case.case_id.contains("silence");
    let dry_rms = if dry_a.is_empty() {
        0.0
    } else {
        (dry_a
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / dry_a.len() as f64)
            .sqrt()
    };
    if !is_silence_case && dry_rms < criteria.technical_gates.min_non_silent_rms {
        tech_failures.push(format!(
            "Dry RMS {:.6} below non-silent minimum {:.6}",
            dry_rms, criteria.technical_gates.min_non_silent_rms
        ));
    }

    // Stage 2–5 bypass identity check (both Stage 2 zero-strength edit and Stages 3–5 bypass)
    if criteria.technical_gates.require_stage2_to_5_identity_bypass {
        let clip_dur_s = dry_a.len() as f64 / f64::from(rate);
        if clip_dur_s >= 0.05 {
            let zero_edit = DryRegionEdit {
                id: "qual-stage2-bypass".to_string(),
                kind: "range".to_string(),
                start_s: 0.0,
                end_s: clip_dur_s.min(0.25),
                min_hz: None,
                max_hz: None,
                note: String::new(),
                action: RegionFixAction::Smooth,
                strength: 0.0,
                crossfade_ms: 12.0,
            };
            match region_edit::apply_dry_region_edit(
                &dry_a,
                &cues_reloaded,
                source_entry,
                &voicing,
                &zero_edit,
            ) {
                Ok(edit_out) => {
                    if edit_out.edited_dry != dry_a || !edit_out.outside_bit_identical {
                        tech_failures.push(
                            "Bypassed Stage 2 zero-strength region edit did not return bit-identical dry output"
                                .to_string(),
                        );
                    }
                }
                Err(err) => {
                    tech_failures.push(format!(
                        "Bypassed Stage 2 zero-strength region edit failed: {err}"
                    ));
                }
            }
        }
        let mut cfg = PostDryPipelineConfig::default();
        cfg.rig.source_index = source_idx;
        cfg.mic_enabled = false;
        cfg.room_enabled = false;
        cfg.plugin_slot.enabled = false;
        let post = pipeline::run_post_dry_pipeline(&dry_a, rate, &cfg, sources, mics, surfaces);
        if post.samples != dry_a {
            tech_failures
                .push("Bypassed Stages 3-5 did not return bit-identical dry output".to_string());
        }
    }

    // Save retained case artifacts (cue packet + dry WAV)
    let case_dir = out_dir.join(&case.case_id);
    std::fs::create_dir_all(&case_dir)?;
    std::fs::write(case_dir.join("cues.json"), &cues_json)?;
    let dry_wav_path = case_dir.join("dry_candidate.wav");
    if dry_wav_path.exists() {
        let _ = std::fs::remove_file(&dry_wav_path);
    }
    write_wav(rate, &dry_a, &dry_wav_path)?;
    let dry_sha = f32_slice_sha256(&dry_a);

    // Musical scoring (independent measurement on rendered `dry_a` audio)
    let pitched_expected: Vec<&ExpectedEvent> = case
        .expected_events
        .iter()
        .filter(|e| e.kind == "pitched")
        .collect();
    let unpitched_expected: Vec<&ExpectedEvent> = case
        .expected_events
        .iter()
        .filter(|e| e.kind == "unpitched")
        .collect();

    let audio_pitch_frames = compute_audio_pitch_frames_for_capability(&dry_a, rate, source_cap);

    let mut pitched_precision = None;
    let mut pitched_recall = None;
    let mut pitched_offset_precision = None;
    let mut pitched_offset_recall = None;
    let mut continuous_pitch_frame_accuracy = None;
    let mut continuous_pitch_octave_error_rate = None;
    let mut unpitched_precision = None;
    let mut unpitched_recall = None;
    let mut false_voicing_unvoiced_rate = None;
    let mut false_voicing_silent_rate = None;

    let mut musical_failures = Vec::new();
    let mut evaluated_any_musical_target = false;

    if criteria.musical_targets.pitched_notes.allow_octave_folding {
        musical_failures.push(
            "Prohibited scorer transform enabled: allow_octave_folding must be false".to_string(),
        );
    }

    if is_silence_case {
        evaluated_any_musical_target = true;
        let total_frames = cues.frame_evidence.len().max(1);
        let voiced_cue_frames = cues
            .frame_evidence
            .iter()
            .filter(|f| f.status == EvidenceStatus::Supported && f.selected_hz.is_some())
            .count();
        let cue_fv_rate = voiced_cue_frames as f64 / total_frames as f64;
        let audio_fv_rate = if audio_pitch_frames.is_empty() {
            0.0
        } else {
            audio_pitch_frames
                .iter()
                .filter(|(_, f0)| f0.is_some())
                .count() as f64
                / audio_pitch_frames.len() as f64
        };
        let fv_rate = cue_fv_rate.max(audio_fv_rate);
        false_voicing_silent_rate = Some(fv_rate);
        if fv_rate
            > criteria
                .musical_targets
                .false_voicing
                .max_false_voicing_silent_rate
            || !cues.notes.is_empty()
            || dry_rms > 1e-6
        {
            musical_failures.push(format!(
                "True-silence control produced false voicing rate {:.4} (cue={:.4}, audio={:.4}), notes={}, dry_rms={:.6}",
                fv_rate,
                cue_fv_rate,
                audio_fv_rate,
                cues.notes.len(),
                dry_rms
            ));
        }
    } else {
        if !pitched_expected.is_empty() {
            evaluated_any_musical_target = true;
            let (p, r, op, or) = score_pitched_events_from_audio(
                &pitched_expected,
                &audio_pitch_frames,
                &criteria.musical_targets.pitched_notes,
            );
            pitched_precision = Some(p);
            pitched_recall = Some(r);
            pitched_offset_precision = Some(op);
            pitched_offset_recall = Some(or);
            if p < criteria.musical_targets.pitched_notes.min_precision
                || r < criteria.musical_targets.pitched_notes.min_recall
            {
                musical_failures.push(format!(
                    "Pitched note onset score below target (precision={:.3}, recall={:.3}; required >= {:.2}/{:.2})",
                    p,
                    r,
                    criteria.musical_targets.pitched_notes.min_precision,
                    criteria.musical_targets.pitched_notes.min_recall
                ));
            }
            if op < criteria.musical_targets.pitched_notes.min_precision
                || or < criteria.musical_targets.pitched_notes.min_recall
            {
                musical_failures.push(format!(
                    "Pitched note offset score below target (offset_precision={:.3}, offset_recall={:.3}; required >= {:.2}/{:.2})",
                    op,
                    or,
                    criteria.musical_targets.pitched_notes.min_precision,
                    criteria.musical_targets.pitched_notes.min_recall
                ));
            }
            if let Some((frame_acc, octave_err)) = score_continuous_voiced_pitch(
                &pitched_expected,
                &audio_pitch_frames,
                &criteria.musical_targets.continuous_voiced_pitch,
            ) {
                continuous_pitch_frame_accuracy = Some(frame_acc);
                continuous_pitch_octave_error_rate = Some(octave_err);
                if frame_acc
                    < criteria
                        .musical_targets
                        .continuous_voiced_pitch
                        .min_frame_accuracy_within_cents
                {
                    musical_failures.push(format!(
                        "Continuous voiced-pitch frame accuracy {:.3} below target {:.2}",
                        frame_acc,
                        criteria
                            .musical_targets
                            .continuous_voiced_pitch
                            .min_frame_accuracy_within_cents
                    ));
                }
                if octave_err
                    > criteria
                        .musical_targets
                        .continuous_voiced_pitch
                        .max_raw_octave_error_rate
                {
                    musical_failures.push(format!(
                        "Raw octave error rate {:.3} exceeds maximum {:.2}",
                        octave_err,
                        criteria
                            .musical_targets
                            .continuous_voiced_pitch
                            .max_raw_octave_error_rate
                    ));
                }
            }
        }

        if !unpitched_expected.is_empty() {
            evaluated_any_musical_target = true;
            let (p, r) = score_unpitched_events(
                &unpitched_expected,
                &dry_a,
                rate,
                &criteria.musical_targets.unpitched_hits,
            );
            unpitched_precision = Some(p);
            unpitched_recall = Some(r);
            if p < criteria.musical_targets.unpitched_hits.min_precision
                || r < criteria.musical_targets.unpitched_hits.min_recall
            {
                musical_failures.push(format!(
                    "Unpitched hit score below target (precision={:.3}, recall={:.3}; required >= {:.2})",
                    p, r, criteria.musical_targets.unpitched_hits.min_precision
                ));
            }
        }

        if evaluated_any_musical_target {
            if let Some(unvoiced_fv) =
                score_unvoiced_false_voicing_rate(&pitched_expected, &audio_pitch_frames)
            {
                false_voicing_unvoiced_rate = Some(unvoiced_fv);
                if unvoiced_fv
                    > criteria
                        .musical_targets
                        .false_voicing
                        .max_false_voicing_unvoiced_rate
                {
                    musical_failures.push(format!(
                        "False voicing rate on unvoiced/silent intervals {:.4} exceeds maximum {:.4}",
                        unvoiced_fv,
                        criteria
                            .musical_targets
                            .false_voicing
                            .max_false_voicing_unvoiced_rate
                    ));
                }
            }
        }
    }

    let musical_status = if !evaluated_any_musical_target {
        "NOT RUN"
    } else if musical_failures.is_empty() {
        "PASS"
    } else {
        "FAIL"
    };

    let executed_application_surfaces = vec!["cli".to_string()];
    let unverified_application_surfaces: Vec<String> = case
        .required_application_surfaces
        .iter()
        .filter(|s| s.as_str() != "cli")
        .cloned()
        .collect();

    let technical_status = if tech_failures.is_empty() {
        "PASS"
    } else {
        "FAIL"
    };
    let overall = if technical_status == "FAIL" || musical_status == "FAIL" {
        "FAIL"
    } else if musical_status == "NOT RUN" || !unverified_application_surfaces.is_empty() {
        "NOT RUN"
    } else {
        "PASS"
    };

    let mut detail_parts = Vec::new();
    detail_parts.extend(tech_failures);
    detail_parts.extend(musical_failures);
    if !unverified_application_surfaces.is_empty() {
        detail_parts.push(format!(
            "Required application surface(s) not executed in CLI run: {}",
            unverified_application_surfaces.join(", ")
        ));
    }
    let detail = if detail_parts.is_empty() {
        format!(
            "Technical gates passed; musical status {}; human listening remains NOT RUN.",
            musical_status
        )
    } else {
        detail_parts.join("; ")
    };

    let application_surface_status = if unverified_application_surfaces.is_empty() {
        "PASS"
    } else {
        "PARTIAL"
    };

    Ok(CaseQualificationResult {
        case_id: case.case_id.clone(),
        source_catalog_id: case.source_catalog_id.clone(),
        display_family: case.display_family.clone(),
        provenance_class: case.provenance_class.clone(),
        partition: case.partition.clone(),
        analyzer_used: analyzer_used_label.to_string(),
        renderer_model_id: source_entry.regen_model.model_id.to_string(),
        asset_provenance_status: "PASS".to_string(),
        technical_status: technical_status.to_string(),
        musical_status: musical_status.to_string(),
        application_surface_status: application_surface_status.to_string(),
        human_review_status: "NOT RUN".to_string(),
        overall_automated_status: overall.to_string(),
        detail,
        sample_rate: Some(rate),
        frame_count: Some(samples.len()),
        original_sha256: Some(orig_sha_before),
        cue_packet_sha256: Some(cue_sha),
        dry_output_sha256: Some(dry_sha),
        pitched_precision,
        pitched_recall,
        pitched_offset_precision,
        pitched_offset_recall,
        continuous_pitch_frame_accuracy,
        continuous_pitch_octave_error_rate,
        unpitched_precision,
        unpitched_recall,
        false_voicing_unvoiced_rate,
        false_voicing_silent_rate,
        executed_application_surfaces,
        unverified_application_surfaces,
        artifacts_dir: Some(case_dir.display().to_string()),
    })
}

fn blocked_case_result(
    case: &FixtureCase,
    source_entry: &SourceEntry,
    reason: String,
) -> CaseQualificationResult {
    let unverified: Vec<String> = case
        .required_application_surfaces
        .iter()
        .filter(|s| s.as_str() != "cli")
        .cloned()
        .collect();
    CaseQualificationResult {
        case_id: case.case_id.clone(),
        source_catalog_id: case.source_catalog_id.clone(),
        display_family: case.display_family.clone(),
        provenance_class: case.provenance_class.clone(),
        partition: case.partition.clone(),
        analyzer_used: "not_executed".to_string(),
        renderer_model_id: source_entry.regen_model.model_id.to_string(),
        asset_provenance_status: "BLOCKED".to_string(),
        technical_status: "BLOCKED".to_string(),
        musical_status: "BLOCKED".to_string(),
        application_surface_status: "NOT RUN".to_string(),
        human_review_status: "NOT RUN".to_string(),
        overall_automated_status: "BLOCKED".to_string(),
        detail: reason,
        sample_rate: None,
        frame_count: None,
        original_sha256: None,
        cue_packet_sha256: None,
        dry_output_sha256: None,
        pitched_precision: None,
        pitched_recall: None,
        pitched_offset_precision: None,
        pitched_offset_recall: None,
        continuous_pitch_frame_accuracy: None,
        continuous_pitch_octave_error_rate: None,
        unpitched_precision: None,
        unpitched_recall: None,
        false_voicing_unvoiced_rate: None,
        false_voicing_silent_rate: None,
        executed_application_surfaces: vec!["cli".to_string()],
        unverified_application_surfaces: unverified,
        artifacts_dir: None,
    }
}

fn source_symbol_key_str(sym: studio_catalog::SourceSymbol) -> &'static str {
    use studio_catalog::SourceSymbol;
    match sym {
        SourceSymbol::Unknown => "unknown",
        SourceSymbol::Voice => "voice",
        SourceSymbol::Guitar => "guitar",
        SourceSymbol::Amp => "amp",
        SourceSymbol::Bowed => "bowed",
        SourceSymbol::Wind => "wind",
        SourceSymbol::Brass => "brass",
        SourceSymbol::Percussion => "percussion",
        SourceSymbol::Keyboard => "keyboard",
        SourceSymbol::Ensemble => "ensemble",
    }
}

/// Build the 138-source qualification coverage matrix directly from the authoritative Rust
/// `studio_catalog` and `reperform::describe_source_capability` (zero handwritten JS capability copies).
pub fn build_coverage_matrix(manifest_path: &Path) -> Result<serde_json::Value> {
    let manifest: QualificationManifest =
        serde_json::from_str(&std::fs::read_to_string(manifest_path)?)?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    if sources.len() != 138 {
        return Err(format!(
            "Expected 138 sources in studio catalog, got {}",
            sources.len()
        )
        .into());
    }

    let mut real_cases_by_id: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut synth_cases_by_id: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();

    for case in &manifest.cases {
        if find_catalog_source(&sources, &case.source_catalog_id).is_none() {
            return Err(format!(
                "manifest.json case '{}' references unknown source_catalog_id '{}'",
                case.case_id, case.source_catalog_id
            )
            .into());
        }
        let bucket = if case.provenance_class == "real_recording" {
            &mut real_cases_by_id
        } else {
            &mut synth_cases_by_id
        };
        bucket
            .entry(case.source_catalog_id.clone())
            .or_default()
            .push(case.case_id.clone());
    }

    let mut families = std::collections::BTreeSet::new();
    let mut regen_kinds = std::collections::BTreeSet::new();
    let mut cap_classes = std::collections::BTreeSet::new();
    let mut rows = Vec::with_capacity(sources.len());

    for (idx, src) in sources.iter().enumerate() {
        families.insert(src.family.clone());
        regen_kinds.insert(src.regen_model.family_kind.id_str().to_string());
        let desc = reperform::describe_source_capability(src);
        cap_classes.insert(desc.capability_id.clone());
        let real_cases = real_cases_by_id.get(&src.id).cloned().unwrap_or_default();
        let synth_cases = synth_cases_by_id.get(&src.id).cloned().unwrap_or_default();
        rows.push(serde_json::json!({
            "catalog_index": idx,
            "catalog_id": src.id,
            "name": src.name,
            "category": src.category.label(),
            "display_family": src.family,
            "symbol": source_symbol_key_str(src.symbol),
            "renderer_model_id": desc.renderer_model_id,
            "renderer_class": desc.renderer_family_kind,
            "analyzer_capability": desc.capability_id,
            "analyzer_label": desc.analyzer_label,
            "analyzer_f0_range_hz": desc.analyzer_f0_range_hz,
            "analyzer_hpf_hz": desc.analyzer_hpf_hz,
            "range_semantics": desc.range_semantics,
            "published_fundamental_range_hz": desc.published_fundamental_range_hz,
            "published_acoustic_bandwidth_hz": desc.published_acoustic_bandwidth_hz,
            "harmonic_synthesis_ceiling_hz": desc.harmonic_synthesis_ceiling_hz,
            "supports_note_repick": desc.supports_note_repick,
            "scope_status": desc.scope_status,
            "claimed_behavior": desc.claimed_behavior,
            "real_recording_cases": real_cases,
            "synthetic_control_cases": synth_cases,
            "automated_technical_status": "NOT RUN",
            "automated_musical_status": "NOT RUN",
            "synthetic_control_status": "NOT RUN",
            "real_recording_acceptance": "NOT RUN",
            "human_review_status": "NOT RUN",
            "application_surfaces": {
                "cli": "NOT RUN",
                "desktop_gpui": "NOT RUN",
                "tauri_packaged": "NOT RUN"
            },
            "limitations": desc.limitations,
        }));
    }

    Ok(serde_json::json!({
        "schema_version": "1.0.0",
        "generated_from": "spectracraft-mono/capture-reference/source-profiles-138.json + spectracraft_mono::reperform::describe_source_capability",
        "baseline_commit": manifest.baseline_commit,
        "source_count": rows.len(),
        "display_family_count": families.len(),
        "renderer_class_count": regen_kinds.len(),
        "capability_class_count": cap_classes.len(),
        "policy": "Catalog presence, renderer availability, synthetic-control success, real-recording acceptance, application-surface checks, and human listening review are tracked as strictly separate fields. No row is marked recording-qualified without real-recording evidence, passing technical/musical gates, and explicit human review.",
        "rows": rows,
    }))
}

/// Write `coverage-matrix.json` atomically via `report_export::atomic_write_bytes` from Rust.
pub fn generate_coverage_matrix_file(
    manifest_path: &Path,
    out_path: &Path,
) -> Result<serde_json::Value> {
    let matrix = build_coverage_matrix(manifest_path)?;
    let mut text = serde_json::to_string_pretty(&matrix)?;
    text.push('\n');
    crate::report_export::atomic_write_bytes(out_path, text.as_bytes())?;
    Ok(serde_json::json!({
        "out_path": out_path.display().to_string(),
        "source_count": matrix["source_count"],
        "display_family_count": matrix["display_family_count"],
        "renderer_class_count": matrix["renderer_class_count"],
        "capability_class_count": matrix["capability_class_count"],
        "sha256": digest::sha256(text.as_bytes()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_real_recording_blocks_without_synthetic_fallback() {
        let dir =
            std::env::temp_dir().join(format!("spectracraft-qual-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        std::env::remove_var("SPECTRACRAFT_MONNIAUX_WAV");
        let report = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("real_monniaux_slow_solo_20110108"),
        )
        .expect("campaign run");
        assert_eq!(report.cases.len(), 1);
        assert_eq!(report.cases[0].overall_automated_status, "BLOCKED");
        assert_eq!(report.cases[0].human_review_status, "NOT RUN");
        assert!(!report.all_required_automated_passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn synthetic_guitar_and_silence_controls_pass_technical_gates() {
        let dir =
            std::env::temp_dir().join(format!("spectracraft-qual-ctrl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let guitar = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("ctrl_guitar_plucked_arpeggio"),
        )
        .expect("guitar control");
        assert_eq!(guitar.cases[0].technical_status, "PASS");
        assert_eq!(guitar.cases[0].human_review_status, "NOT RUN");

        let silence = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("ctrl_true_silence"),
        )
        .expect("silence control");
        assert_eq!(silence.cases[0].overall_automated_status, "PASS");
        assert_eq!(silence.cases[0].false_voicing_silent_rate, Some(0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn coverage_matrix_matches_138_source_catalog_ids() {
        let matrix_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("coverage-matrix.json");
        let val: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(matrix_path).expect("read matrix"))
                .expect("parse matrix");
        let rows = val["rows"].as_array().expect("rows array");
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        assert_eq!(rows.len(), sources.len());
        for (row, src) in rows.iter().zip(sources.iter()) {
            assert_eq!(row["catalog_id"].as_str(), Some(src.id.as_str()));
            assert_eq!(row["human_review_status"].as_str(), Some("NOT RUN"));
        }
    }

    #[test]
    fn r09_all_manifest_catalog_ids_resolve_in_source_catalog() {
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let manifest: QualificationManifest =
            serde_json::from_str(&std::fs::read_to_string(manifest_path).expect("read manifest"))
                .expect("parse manifest");
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        for case in &manifest.cases {
            assert!(
                find_catalog_source(&sources, &case.source_catalog_id).is_some(),
                "Manifest case '{}' references missing catalog ID '{}'",
                case.case_id,
                case.source_catalog_id
            );
        }
    }

    #[test]
    fn r10_corrupted_dry_audio_fails_independent_pitch_scoring() {
        let rate = 48_000_u32;
        let expected = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.15,
                offset_s: 0.65,
                hz: Some(220.0),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.75,
                offset_s: 1.25,
                hz: Some(330.0),
            },
        ];
        let exp_refs: Vec<&ExpectedEvent> = expected.iter().collect();

        // Synthesize audio with an octave error on the second note (660 Hz instead of 330 Hz)
        let mut bad_dry = vec![0.0_f32; rate as usize * 2];
        for (onset, offset, hz) in [(0.15, 0.65, 220.0), (0.75, 1.25, 660.0)] {
            let s = (onset * rate as f64) as usize;
            let e = (offset * rate as f64) as usize;
            for (offset_idx, sample) in bad_dry[s..e].iter_mut().enumerate() {
                let lt = offset_idx as f64 / rate as f64;
                *sample = (0.3 * (TAU * hz * lt).sin()) as f32;
            }
        }
        let frames = compute_audio_pitch_frames(&bad_dry, rate);
        let note_criteria = PitchedNoteCriteria {
            min_precision: 0.95,
            min_recall: 0.95,
            onset_tolerance_ms: 50.0,
            pitch_tolerance_cents: 50.0,
            offset_tolerance_min_ms: 50.0,
            offset_tolerance_duration_fraction: 0.20,
            allow_octave_folding: false,
        };
        let cont_criteria = ContinuousVoicedPitchCriteria {
            min_frame_accuracy_within_cents: 0.95,
            pitch_tolerance_cents: 50.0,
            max_raw_octave_error_rate: 0.01,
            count_unresolved_as_incorrect: true,
        };
        let (prec, rec, _, _) = score_pitched_events_from_audio(&exp_refs, &frames, &note_criteria);
        assert!(
            rec < 0.95 || prec < 0.95,
            "Octave-shifted dry audio must fail pitched event scoring (p={prec}, r={rec})"
        );
        let (acc, oct_err) =
            score_continuous_voiced_pitch(&exp_refs, &frames, &cont_criteria).expect("cont score");
        assert!(acc < 0.6, "Expected low continuous accuracy, got {acc}");
        assert!(
            oct_err > 0.3,
            "Expected high raw octave error rate, got {oct_err}"
        );
    }

    #[test]
    fn f14_stereo_wav_with_expected_channels_2_is_unconditionally_blocked() {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-qual-f14-stereo-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let stereo_wav = dir.join("stereo_silence.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        {
            let mut w = hound::WavWriter::create(&stereo_wav, spec).unwrap();
            for _ in 0..(48_000 * 2) {
                w.write_sample(0.0_f32).unwrap();
            }
            w.finalize().unwrap();
        }
        let case = FixtureCase {
            case_id: "f14_stereo_silence_probe".to_string(),
            source_catalog_id:
                "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_"
                    .to_string(),
            display_family: "Electric Guitar".to_string(),
            provenance_class: "real_recording".to_string(),
            partition: "control".to_string(),
            performance_group: "stereo_reject".to_string(),
            required_capabilities: vec!["deterministic_dry_render".to_string()],
            dataset: None,
            source_url: None,
            asset_identifier: None,
            attribution: None,
            license: None,
            performer_identity: None,
            release_identifier: None,
            publisher_checksum: None,
            conversion_lineage: None,
            annotation_reference: None,
            annotation_sha256: None,
            upstream_original_sha256: None,
            local_wav_env_var: None,
            local_wav_path: Some(stereo_wav.display().to_string()),
            expected_wav_sha256: None,
            expected_sample_rate: Some(48_000),
            expected_channels: Some(2),
            expected_frame_count: Some(48_000),
            recording_specific_diagnostic_windows_s: Vec::new(),
            required_application_surfaces: vec!["cli".to_string()],
            expected_events: Vec::new(),
            notes: None,
        };
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let criteria: QualificationCriteria =
            serde_json::from_str(&std::fs::read_to_string(criteria_path).unwrap()).unwrap();
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = mic_catalog();
        let surfaces = surface_catalog();

        let res = evaluate_case(&case, &criteria, &sources, &mics, &surfaces, &dir).unwrap();
        assert_eq!(res.asset_provenance_status, "BLOCKED");
        assert_eq!(res.application_surface_status, "NOT RUN");
        assert_eq!(
            res.overall_automated_status, "BLOCKED",
            "stereo input must be blocked even when expected_channels=2, got: {} ({})",
            res.overall_automated_status, res.detail
        );
        assert!(res.detail.contains("1-channel"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expanded_semitone_legato_cello_and_flute_controls_pass_and_simultaneous_chord_is_not_claimed(
    ) {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-qual-expanded-ctrl-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        for case_id in [
            "ctrl_guitar_semitone_legato",
            "ctrl_bowed_cello_sustained",
            "ctrl_woodwind_flute_sustained",
        ] {
            let rep =
                run_qualification_campaign(&manifest_path, &criteria_path, &dir, Some(case_id))
                    .unwrap_or_else(|e| panic!("run {case_id}: {e}"));
            assert_eq!(
                rep.cases[0].overall_automated_status, "PASS",
                "Expected {case_id} PASS, got {}: {}",
                rep.cases[0].overall_automated_status, rep.cases[0].detail
            );
        }

        // Verify monophonic YIN scorer does NOT claim 1.0 recall on simultaneous polyphonic dyads
        let rate = 48_000_u32;
        let mut dyad = vec![0.0_f32; rate as usize * 2];
        let s = (0.20 * f64::from(rate)) as usize;
        let e = (0.90 * f64::from(rate)) as usize;
        for (idx, slot) in dyad[s..e].iter_mut().enumerate() {
            let lt = idx as f64 / f64::from(rate);
            *slot = (0.20 * (TAU * 261.63 * lt).sin() + 0.20 * (TAU * 329.63 * lt).sin()) as f32;
        }
        let expected_dyad = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.90,
                hz: Some(261.63),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.90,
                hz: Some(329.63),
            },
        ];
        let refs: Vec<&ExpectedEvent> = expected_dyad.iter().collect();
        let note_criteria = PitchedNoteCriteria {
            min_precision: 0.95,
            min_recall: 0.95,
            onset_tolerance_ms: 50.0,
            pitch_tolerance_cents: 50.0,
            offset_tolerance_min_ms: 50.0,
            offset_tolerance_duration_fraction: 0.20,
            allow_octave_folding: false,
        };
        let frames = compute_audio_pitch_frames(&dyad, rate);
        let (_, rec, _, _) = score_pitched_events_from_audio(&refs, &frames, &note_criteria);
        assert!(
            rec <= 0.55,
            "Monophonic YIN scorer cannot evaluate simultaneous polyphonic dyads at >=0.95 recall (got {rec})"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_non_guitar_bass_tuba_piccolo_and_vibraphone_controls_pass_qualification() {
        let dir = std::env::temp_dir().join(format!(
            "spectracraft-qual-nonguitar-ctrl-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        for case_id in [
            "ctrl_bass_low_register",
            "ctrl_brass_tuba_low_register",
            "ctrl_woodwind_piccolo_high_register",
            "ctrl_percussion_vibraphone_pitched",
        ] {
            let rep =
                run_qualification_campaign(&manifest_path, &criteria_path, &dir, Some(case_id))
                    .unwrap_or_else(|e| panic!("run {case_id}: {e}"));
            assert_eq!(
                rep.cases[0].overall_automated_status, "PASS",
                "Expected {case_id} PASS, got {}: {}",
                rep.cases[0].overall_automated_status, rep.cases[0].detail
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn section6_independent_scorer_audit_without_production_renderer() {
        // Verify frozen criteria.json SHA-256 is untouched (`allow_octave_folding: false`).
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let criteria_bytes = std::fs::read(&criteria_path).expect("read criteria.json");
        assert_eq!(
            digest::sha256(&criteria_bytes),
            "32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96",
            "Frozen criteria.json digest must never be modified or weakened"
        );
        let criteria: QualificationCriteria =
            serde_json::from_slice(&criteria_bytes).expect("parse criteria.json");
        assert!(!criteria.musical_targets.pitched_notes.allow_octave_folding);

        let rate = 48_000_u32;
        let fs = f64::from(rate);

        // 1. Low bass fundamental (E1 = 41.20 Hz) + pre-onset silence guard (0% false voicing)
        let mut bass_sig = vec![0.0_f32; rate as usize * 2];
        let s1 = (0.30 * fs) as usize;
        let e1 = (1.20 * fs) as usize;
        for (i, slot) in bass_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.010).min(1.0) * (-(lt / 0.70)).exp();
            *slot =
                (0.32 * env * ((TAU * 41.20 * lt).sin() + 0.40 * (TAU * 82.40 * lt).sin())) as f32;
        }
        let exp_bass = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(41.20),
        }];
        let exp_bass_refs: Vec<&ExpectedEvent> = exp_bass.iter().collect();
        let bass_frames = compute_audio_pitch_frames_for_capability(
            &bass_sig,
            rate,
            reperform::SourceAnalysisCapability::LowRegisterBassPitched,
        );
        let (bp, br, _, _) = score_pitched_events_from_audio(
            &exp_bass_refs,
            &bass_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let (b_acc, b_oct) = score_continuous_voiced_pitch(
            &exp_bass_refs,
            &bass_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        let b_fv = score_unvoiced_false_voicing_rate(&exp_bass_refs, &bass_frames).unwrap();
        assert_eq!((bp, br), (1.0, 1.0), "low bass 41.20 Hz onset match");
        assert!(
            b_acc >= 0.98 && b_oct == 0.0,
            "low bass acc={b_acc}, oct={b_oct}"
        );
        assert_eq!(
            b_fv, 0.0,
            "pre-onset half-window silence must produce 0 false voicing"
        );

        // 2. Low brass fundamental (D1 = 36.71 Hz)
        let mut tuba_sig = vec![0.0_f32; rate as usize * 2];
        for (i, slot) in tuba_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.025).min(1.0);
            *slot = (0.30
                * env
                * ((TAU * 36.71 * lt).sin()
                    + 0.50 * (TAU * 73.42 * lt).sin()
                    + 0.25 * (TAU * 110.13 * lt).sin())) as f32;
        }
        let exp_tuba = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(36.71),
        }];
        let exp_tuba_refs: Vec<&ExpectedEvent> = exp_tuba.iter().collect();
        let tuba_frames = compute_audio_pitch_frames_for_capability(
            &tuba_sig,
            rate,
            reperform::SourceAnalysisCapability::BrassPitched,
        );
        let (tp, tr, _, _) = score_pitched_events_from_audio(
            &exp_tuba_refs,
            &tuba_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let (t_acc, t_oct) = score_continuous_voiced_pitch(
            &exp_tuba_refs,
            &tuba_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert_eq!((tp, tr), (1.0, 1.0));
        assert!(t_acc >= 0.98 && t_oct == 0.0);

        // 3. Solo voice vibrato (+/- 30 cents at 5.5 Hz around 220 Hz)
        let mut vib_sig = vec![0.0_f32; rate as usize * 2];
        let mut phase = 0.0_f64;
        for (i, slot) in vib_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let cents_mod = 30.0 * (TAU * 5.5 * lt).sin();
            let inst_hz = 220.0 * 2.0_f64.powf(cents_mod / 1200.0);
            phase += TAU * inst_hz / fs;
            *slot = (0.28 * (phase.sin() + 0.35 * (2.0 * phase).sin())) as f32;
        }
        let exp_vib = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(220.0),
        }];
        let exp_vib_refs: Vec<&ExpectedEvent> = exp_vib.iter().collect();
        let vib_frames = compute_audio_pitch_frames_for_capability(
            &vib_sig,
            rate,
            reperform::SourceAnalysisCapability::SoloVoice,
        );
        let (v_acc, v_oct) = score_continuous_voiced_pitch(
            &exp_vib_refs,
            &vib_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert!(
            v_acc >= 0.95 && v_oct == 0.0,
            "vibrato acc={v_acc}, oct={v_oct}"
        );

        // 4. Continuous pitch bend (196 Hz -> 220 Hz = +200 cents bend -> single continuous contour)
        let mut bend_sig = vec![0.0_f32; rate as usize * 2];
        let mut b_phase = 0.0_f64;
        for (i, slot) in bend_sig[s1..e1].iter_mut().enumerate() {
            let frac = i as f64 / (e1 - s1) as f64;
            let inst_hz = 196.0 * 2.0_f64.powf((200.0 * frac) / 1200.0);
            b_phase += TAU * inst_hz / fs;
            *slot = (0.28 * (b_phase.sin() + 0.30 * (2.0 * b_phase).sin())) as f32;
        }
        let bend_frames = compute_audio_pitch_frames_for_capability(
            &bend_sig,
            rate,
            reperform::SourceAnalysisCapability::GuitarPitched,
        );
        let voiced_bend: Vec<f64> = bend_frames.iter().filter_map(|&(_, f)| f).collect();
        assert!(voiced_bend.len() >= 75);
        assert!((voiced_bend.first().unwrap() - 196.0).abs() < 6.0);
        assert!((voiced_bend.last().unwrap() - 220.0).abs() < 6.0);

        // 5. Natural exponential release decay (note decays smoothly below noise gate without false re-triggers)
        let mut decay_sig = vec![0.0_f32; rate as usize * 2];
        let sd = (0.20 * fs) as usize;
        let ed = (1.60 * fs) as usize;
        for (i, slot) in decay_sig[sd..ed].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (-lt / 0.22).exp();
            *slot = (0.35 * env * (TAU * 330.0 * lt).sin()) as f32;
        }
        let decay_frames = compute_audio_pitch_frames_for_capability(
            &decay_sig,
            rate,
            reperform::SourceAnalysisCapability::KeyboardStruckPitched,
        );
        let decay_events = detect_audio_pitched_events(&decay_frames);
        assert_eq!(
            decay_events.len(),
            1,
            "natural decay must not fragment into multiple events"
        );
        assert!(cents_diff(decay_events[0].median_hz, 330.0) < 10.0);

        // 6. Unvoiced broadband breath/fricative noise + silence -> 0% false voicing
        let mut noise_sig = vec![0.0_f32; rate as usize * 2];
        let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
        for slot in &mut noise_sig[s1..e1] {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((rng >> 32) as f64 / f64::from(u32::MAX)) * 2.0 - 1.0;
            *slot = (0.12 * u) as f32;
        }
        let noise_frames = compute_audio_pitch_frames_for_capability(
            &noise_sig,
            rate,
            reperform::SourceAnalysisCapability::SoloVoice,
        );
        let noise_fv = score_unvoiced_false_voicing_rate(&[], &noise_frames).unwrap();
        assert_eq!(
            noise_fv, 0.0,
            "broadband aperiodic noise must report 0 false voicing"
        );

        // 7. Octave error injection on low brass (73.42 Hz synthesized vs 36.71 Hz expected -> MUST FAIL)
        let mut oct_bad = vec![0.0_f32; rate as usize * 2];
        for (i, slot) in oct_bad[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.30 * (TAU * 73.42 * lt).sin()) as f32;
        }
        let oct_frames = compute_audio_pitch_frames_for_capability(
            &oct_bad,
            rate,
            reperform::SourceAnalysisCapability::BrassPitched,
        );
        let (oct_acc, oct_err) = score_continuous_voiced_pitch(
            &exp_tuba_refs,
            &oct_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert_eq!(oct_acc, 0.0);
        assert!(
            oct_err
                > criteria
                    .musical_targets
                    .continuous_voiced_pitch
                    .max_raw_octave_error_rate,
            "2f octave error must exceed 1% ceiling without octave folding (got {oct_err})"
        );

        // 8. Pitched percussion mallet strikes (523.25 Hz + 4f overtone) & high woodwind (2637 Hz)
        let mut mallet_sig = vec![0.0_f32; rate as usize * 2];
        for (on, off, hz) in [(0.20, 0.75, 523.25), (0.90, 1.50, 2637.02)] {
            let ms = (on * fs) as usize;
            let me = (off * fs) as usize;
            for (i, slot) in mallet_sig[ms..me].iter_mut().enumerate() {
                let lt = i as f64 / fs;
                let env = (lt / 0.004).min(1.0) * (-lt / 0.45).exp();
                *slot = (0.30 * env * ((TAU * hz * lt).sin() + 0.20 * (TAU * 4.0 * hz * lt).sin()))
                    as f32;
            }
        }
        let exp_mallet = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.75,
                hz: Some(523.25),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.90,
                offset_s: 1.50,
                hz: Some(2637.02),
            },
        ];
        let exp_mallet_refs: Vec<&ExpectedEvent> = exp_mallet.iter().collect();
        let mallet_frames = compute_audio_pitch_frames_for_capability(
            &mallet_sig,
            rate,
            reperform::SourceAnalysisCapability::PitchedPercussionModal,
        );
        let (mp, mr, _, _) = score_pitched_events_from_audio(
            &exp_mallet_refs,
            &mallet_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert_eq!((mp, mr), (1.0, 1.0));

        // 9. Unpitched percussion noise transients
        let unpitched_buf = synthesize_builtin_control(
            "builtin:ctrl_unpitched_percussion_clicks",
            rate,
            rate as usize * 2,
        )
        .unwrap();
        let exp_hits = [
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.28,
                hz: None,
            },
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 0.70,
                offset_s: 0.78,
                hz: None,
            },
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 1.20,
                offset_s: 1.28,
                hz: None,
            },
        ];
        let exp_hit_refs: Vec<&ExpectedEvent> = exp_hits.iter().collect();
        let (up, ur) = score_unpitched_events(
            &exp_hit_refs,
            &unpitched_buf,
            rate,
            &criteria.musical_targets.unpitched_hits,
        );
        assert_eq!((up, ur), (1.0, 1.0));
    }
}
