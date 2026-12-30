// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Automatic Three-Mode Non-Destructive Audio Ingest Router (`Phase 3` of VectraCraft Volume IV).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, zero non-test `unwrap`/`expect`)
//! routing any incoming single-track or multi-zone `.wav` asset deterministically across:
//! 1. **`IngestMode::ForensicHeal`** — triggered when `KINGPIN-02` sub-6-frame micro-dropouts,
//!    hard digital rail clipping (`>= 3` consecutive samples at `>= 0.9999`), or `KINGPIN-03`
//!    stationary `50/60/100/120 Hz` mains Faraday hum (discriminated against dispersive/decaying
//!    `82.41 Hz` `E2` musical string fundamentals) are detected.
//! 2. **`IngestMode::EqualDepthStudioReRecord`** — triggered when `Law 48` / `Law 49` detects a
//!    pre-normalized `16-bit` imposter (`Delta_q > 2.0 LSBs`), low intrinsic quantum resolution
//!    (`B_true < 15.0` bits), foreground loudness drift (`|L_raw - (-16.0 LUFS)| > 1.5 LU`), or
//!    elevated post-alignment background hiss (`F_raw + G_align > -90.0 dBFS`).
//! 3. **`IngestMode::ZeroJudgmentWaveImageStream`** — selected for clean, studio-balanced (`>= 15.0`
//!    true bits, `|L_raw - (-16.0 LUFS)| <= 1.5 LU`, `F_raw + G_align <= -90.0 dBFS`) assets when
//!    zero-copy `1-to-1` Wave-Image streaming (`Laws 45–47`) is enabled.

use std::f64::consts::TAU;

use super::equal_depth_canvas::{
    rerecord_to_equal_depth_studio_canvas, EqualDepthConfig, EqualDepthZoneReceipt, UniversalWav,
};
use super::real_recording_acoustic_guard_and_healer::RealRecordingWassersteinHealer;

/// Deterministic destination pipeline selected by `route_incoming_audio_asset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngestMode {
    /// Route through `RealRecordingWassersteinHealer` / mains-hum / rail-clip forensic repair first.
    ForensicHeal,
    /// Route through `Law 48` / `Law 49` Equal-Depth `24-Bit` Studio-Canvas Re-Recorder (`-16.0 LUFS`).
    EqualDepthStudioReRecord,
    /// Mount and stream directly via `Laws 45–47` Zero-Judgment `1-to-1` Wave-Image Virtual Mount.
    ZeroJudgmentWaveImageStream,
}

impl IngestMode {
    /// Short human-readable workstation badge label for the Right-Pane GPUI Inspector.
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::ForensicHeal => "Mode 1 · Forensic Heal (Dropout / Clip / Hum)",
            Self::EqualDepthStudioReRecord => "Mode 2 · Equal-Depth 24-Bit Studio Re-Record",
            Self::ZeroJudgmentWaveImageStream => "Mode 3 · Zero-Copy 1:1 Wave-Image Stream",
        }
    }
}

/// User-configurable thresholds governing `route_incoming_audio_asset`.
#[derive(Clone, Debug)]
pub struct IngestPolicy {
    pub label: String,
    pub prefer_zero_copy_mount: bool,
    pub target_studio_lufs: f64,
    pub max_zero_copy_lufs_drift_lu: f64,
    pub min_zero_copy_true_bits: f64,
    pub max_zero_copy_boosted_floor_dbfs: f64,
    pub micro_dropout_thresh_db: f64,
}

impl Default for IngestPolicy {
    fn default() -> Self {
        Self {
            label: String::from("IncomingAudioZone"),
            prefer_zero_copy_mount: true,
            target_studio_lufs: -16.0,
            max_zero_copy_lufs_drift_lu: 1.5,
            min_zero_copy_true_bits: 15.0,
            max_zero_copy_boosted_floor_dbfs: -90.0,
            micro_dropout_thresh_db: -13.5,
        }
    }
}

/// Complete forensic + Equal-Depth diagnostic receipt produced by `route_incoming_audio_asset`.
#[derive(Clone, Debug)]
pub struct IngestRouteReceipt {
    pub mode: IngestMode,
    pub reason: String,
    pub micro_dropout_hops: usize,
    pub hard_clipped_runs: usize,
    pub stationary_mains_hum_hz: Option<f64>,
    pub equal_depth_receipt: EqualDepthZoneReceipt,
}

/// Counts runs of `>= 3` consecutive digital-rail-clipped samples (`|x| >= 0.9999`).
pub fn count_hard_rail_clip_runs(channels: &[Vec<f64>]) -> usize {
    let mut runs = 0_usize;
    for ch in channels {
        let mut streak = 0_usize;
        for &v in ch {
            if v.is_finite() && v.abs() >= 0.9999 {
                streak += 1;
                if streak == 3 {
                    runs += 1;
                }
            } else {
                streak = 0;
            }
        }
    }
    runs
}

/// `KINGPIN-03`-compliant pure-`std` stationary mains Faraday hum probe (`50 / 60 / 100 / 120 Hz`):
/// requires narrowband tone dominance (`>= 12%` of broadband RMS and `>= 10x` adjacent `+-7 Hz`
/// sidebands) together with near-zero envelope decay (`> -0.10 s^-1`) and zero stiff-string fourth
/// partial dispersion (`B < 2.5e-5`), protecting decaying or dispersive `82.41 Hz` `E2` guitar notes.
pub fn detect_stationary_mains_hum_hz(
    signal: &[f64],
    onset_frame: usize,
    sample_rate: u32,
) -> Option<f64> {
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let active = if onset_frame < signal.len() {
        &signal[onset_frame..]
    } else {
        signal
    };
    let min_active = ((0.45 * fs).round() as usize).max(4_096);
    if active.len() < min_active {
        return None;
    }
    let global_rms = (active
        .iter()
        .map(|&v| {
            if v.is_finite() {
                let c = v.clamp(-1.0e6, 1.0e6);
                c * c
            } else {
                0.0
            }
        })
        .sum::<f64>()
        / (active.len() as f64))
        .sqrt();
    if !global_rms.is_finite() || global_rms < 1.0e-6 {
        return None;
    }

    let skip = ((0.045 * fs).round() as usize).min(active.len() / 8);
    let usable = active.len().saturating_sub(skip);
    let min_win = ((0.30 * fs).round() as usize).max(1_024);
    if usable <= min_win {
        return None;
    }
    let slice_len = (usable / 3).max(min_win).min(usable);
    let early_slice = &active[skip..skip + slice_len];
    let late_start = active.len() - slice_len;
    if late_start <= skip {
        return None;
    }
    let late_slice = &active[late_start..];
    let elapsed_sec = ((late_start - skip) as f64 / fs).max(0.05);

    let measure_amp = |seg: &[f64], freq: f64| -> f64 {
        let step = TAU * freq / fs;
        let (ss, cs) = step.sin_cos();
        let (mut c, mut s, mut re, mut im) = (1.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let denom = seg.len().max(1) as f64;
        for (i, &val) in seg.iter().enumerate() {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / denom).cos());
            let x = if val.is_finite() {
                val.clamp(-1.0e6, 1.0e6) * w
            } else {
                0.0
            };
            re += x * c;
            im -= x * s;
            let nc = c * cs - s * ss;
            let ns = s * cs + c * ss;
            if (i & 63) == 63 {
                let inv = (nc * nc + ns * ns).sqrt().max(1.0e-15).recip();
                c = nc * inv;
                s = ns * inv;
            } else {
                c = nc;
                s = ns;
            }
        }
        4.0 * (re * re + im * im).sqrt() / denom
    };

    for &cand_hz in &[50.0_f64, 60.0, 100.0, 120.0] {
        if 4.4 * cand_hz >= 0.46 * fs {
            continue;
        }
        let early_amp = measure_amp(early_slice, cand_hz);
        if !early_amp.is_finite() || early_amp < 0.12 * global_rms {
            continue;
        }
        let side_lo = measure_amp(early_slice, cand_hz - 7.0);
        let side_hi = measure_amp(early_slice, cand_hz + 7.0);
        if !side_lo.is_finite()
            || !side_hi.is_finite()
            || early_amp < 8.0 * side_lo.max(side_hi).max(1.0e-9)
        {
            continue;
        }
        let late_amp = measure_amp(late_slice, cand_hz);
        if !late_amp.is_finite() {
            continue;
        }
        let decay_rate_per_sec = (late_amp.max(1.0e-9) / early_amp.max(1.0e-9)).ln() / elapsed_sec;
        if !decay_rate_per_sec.is_finite() || decay_rate_per_sec <= -0.10 {
            continue; // Natural decaying acoustic note — NOT stationary mains hum!
        }

        // Check stiff-string 4th-partial dispersion B >= 2.5e-5 (KINGPIN-03 musical string guard)
        let mut best_f4 = 4.0 * cand_hz;
        let mut best_a4 = 0.0_f64;
        for step_idx in 0..=24_usize {
            let f_try = 4.0 * cand_hz * (1.0 + 0.0002 * (step_idx as f64));
            let a_try = measure_amp(early_slice, f_try);
            if a_try > best_a4 {
                best_a4 = a_try;
                best_f4 = f_try;
            }
        }
        let estimated_b = if best_a4 >= 0.04 * early_amp {
            (((best_f4 / cand_hz) / 4.0).powi(2) - 1.0) / 16.0
        } else {
            0.0
        };
        if estimated_b >= 2.5e-5 {
            continue;
        }
        return Some(cand_hz);
    }
    None
}

/// Evaluates `wav` against forensic damage detectors (`KINGPIN-02`, rail clipping, `KINGPIN-03`
/// stationary mains hum) and `Law 49` Equal-Depth quantum/loudness/floor diagnostics, returning the
/// deterministic `IngestRouteReceipt`.
pub fn route_incoming_audio_asset(wav: &UniversalWav, policy: IngestPolicy) -> IngestRouteReceipt {
    let safe_target_lufs = if policy.target_studio_lufs.is_finite() {
        policy.target_studio_lufs.clamp(-60.0, 0.0)
    } else {
        -16.0
    };
    let eq_cfg = EqualDepthConfig {
        label: policy.label.clone(),
        target_lufs: safe_target_lufs,
        peak_ceiling_dbfs: -2.20,
        target_clean_floor_dbfs: -94.0,
    };
    let eq_eval = rerecord_to_equal_depth_studio_canvas(wav, eq_cfg);
    let receipt = eq_eval.receipt;

    // 1. Check forensic defects across all channels: micro-dropouts, hard rail clips, mains hum
    let safe_sr = wav.sample_rate.clamp(8_000, 384_000);
    let hop = ((safe_sr as usize) / 200).max(128);
    let mut micro_dropout_hops = 0_usize;
    for ch in &wav.ch_data {
        let active = if receipt.playable_onset_frame < ch.len() {
            &ch[receipt.playable_onset_frame..]
        } else {
            ch.as_slice()
        };
        if active.len() >= hop * 10 {
            let num_frames = active.len() / hop;
            let mut frame_rms = Vec::with_capacity(num_frames);
            for f_idx in 0..num_frames {
                let slice = &active[f_idx * hop..(f_idx + 1) * hop];
                let e = slice
                    .iter()
                    .map(|&v| {
                        if v.is_finite() {
                            let s = v.clamp(-1.0e6, 1.0e6);
                            s * s
                        } else {
                            0.0
                        }
                    })
                    .sum::<f64>()
                    / (hop as f64);
                frame_rms.push(e.sqrt());
            }
            let safe_dropout_db = if policy.micro_dropout_thresh_db.is_finite()
                && policy.micro_dropout_thresh_db < 0.0
            {
                policy.micro_dropout_thresh_db
            } else {
                -13.5
            };
            let hits = RealRecordingWassersteinHealer::detect_sub6frame_micro_dropouts(
                &frame_rms,
                safe_dropout_db,
            );
            micro_dropout_hops += hits.len();
        }
    }

    let hard_clipped_runs = count_hard_rail_clip_runs(&wav.ch_data);
    let stationary_mains_hum_hz = wav
        .ch_data
        .iter()
        .find_map(|ch| detect_stationary_mains_hum_hz(ch, receipt.playable_onset_frame, safe_sr));

    if micro_dropout_hops > 0 || hard_clipped_runs > 0 || stationary_mains_hum_hz.is_some() {
        let mut reasons: Vec<String> = Vec::new();
        if micro_dropout_hops > 0 {
            reasons.push(format!(
                "{micro_dropout_hops} sub-6-frame micro-dropout hop(s)"
            ));
        }
        if hard_clipped_runs > 0 {
            reasons.push(format!("{hard_clipped_runs} digital rail-clip run(s)"));
        }
        if let Some(hum_hz) = stationary_mains_hum_hz {
            reasons.push(format!("stationary {hum_hz:.0} Hz Faraday mains hum"));
        }
        return IngestRouteReceipt {
            mode: IngestMode::ForensicHeal,
            reason: format!("Forensic defect detected: {}", reasons.join(", ")),
            micro_dropout_hops,
            hard_clipped_runs,
            stationary_mains_hum_hz,
            equal_depth_receipt: receipt,
        };
    }

    // 2. Check Law 48 / Law 49 Equal-Depth Studio Re-Record triggers
    let lufs_drift = (receipt.raw_lufs_active - safe_target_lufs).abs();
    let boosted_raw_floor_dbfs = receipt.raw_analog_floor_dbfs + receipt.applied_lift_db;

    if receipt.is_prenormalized_imposter {
        return IngestRouteReceipt {
            mode: IngestMode::EqualDepthStudioReRecord,
            reason: format!(
                "Pre-normalized {}-bit imposter detected ({:.0}-LSB coarse step, {:.2} true bits)",
                receipt.container_bits, receipt.detected_quantum_lsb, receipt.detected_true_bits
            ),
            micro_dropout_hops: 0,
            hard_clipped_runs: 0,
            stationary_mains_hum_hz: None,
            equal_depth_receipt: receipt,
        };
    }

    if !policy.min_zero_copy_true_bits.is_finite()
        || !policy.target_studio_lufs.is_finite()
        || !policy.max_zero_copy_lufs_drift_lu.is_finite()
        || !policy.max_zero_copy_boosted_floor_dbfs.is_finite()
    {
        return IngestRouteReceipt {
            mode: IngestMode::EqualDepthStudioReRecord,
            reason: String::from(
                "Non-finite ingest policy threshold supplied; routing safely to Equal-Depth 24-bit studio re-record",
            ),
            micro_dropout_hops: 0,
            hard_clipped_runs: 0,
            stationary_mains_hum_hz: None,
            equal_depth_receipt: receipt,
        };
    }

    if receipt.detected_true_bits < policy.min_zero_copy_true_bits {
        return IngestRouteReceipt {
            mode: IngestMode::EqualDepthStudioReRecord,
            reason: format!(
                "Low intrinsic quantum depth ({:.2} true bits < {:.1}-bit studio threshold)",
                receipt.detected_true_bits, policy.min_zero_copy_true_bits
            ),
            micro_dropout_hops: 0,
            hard_clipped_runs: 0,
            stationary_mains_hum_hz: None,
            equal_depth_receipt: receipt,
        };
    }

    if lufs_drift > policy.max_zero_copy_lufs_drift_lu {
        return IngestRouteReceipt {
            mode: IngestMode::EqualDepthStudioReRecord,
            reason: format!(
                "Foreground loudness {:.2} LUFS differs from {:.1} LUFS studio plane by {:.2} LU",
                receipt.raw_lufs_active, policy.target_studio_lufs, lufs_drift
            ),
            micro_dropout_hops: 0,
            hard_clipped_runs: 0,
            stationary_mains_hum_hz: None,
            equal_depth_receipt: receipt,
        };
    }

    if boosted_raw_floor_dbfs > policy.max_zero_copy_boosted_floor_dbfs {
        return IngestRouteReceipt {
            mode: IngestMode::EqualDepthStudioReRecord,
            reason: format!(
                "Post-alignment analog floor {:.2} dBFS exceeds {:.1} dBFS studio hiss ceiling",
                boosted_raw_floor_dbfs, policy.max_zero_copy_boosted_floor_dbfs
            ),
            micro_dropout_hops: 0,
            hard_clipped_runs: 0,
            stationary_mains_hum_hz: None,
            equal_depth_receipt: receipt,
        };
    }

    if !policy.prefer_zero_copy_mount {
        return IngestRouteReceipt {
            mode: IngestMode::EqualDepthStudioReRecord,
            reason: String::from(
                "Zero-copy Wave-Image mount disabled by policy; routing to Equal-Depth 24-bit studio re-record",
            ),
            micro_dropout_hops: 0,
            hard_clipped_runs: 0,
            stationary_mains_hum_hz: None,
            equal_depth_receipt: receipt,
        };
    }

    // 3. Clean, balanced 24-bit studio asset -> Mode 3 Zero-Judgment 1:1 Wave-Image Stream
    IngestRouteReceipt {
        mode: IngestMode::ZeroJudgmentWaveImageStream,
        reason: format!(
            "Clean {:.1}-bit studio zone at {:.2} LUFS (floor {:.1} dBFS) ready for Zero-Copy 1:1 Wave-Image mount",
            receipt.detected_true_bits, receipt.raw_lufs_active, boosted_raw_floor_dbfs
        ),
        micro_dropout_hops: 0,
        hard_clipped_runs: 0,
        stationary_mains_hum_hz: None,
        equal_depth_receipt: receipt,
    }
}

#[path = "ingest_intent_body_lift.rs"]
pub mod intent_body_lift;
pub use intent_body_lift::{
    apply_optional_4band_upward_body_lift, execute_engineer_audio_import,
    execute_idempotent_engineer_audio_import, heal_4band_with_rosetta_prior,
    measure_stereo_k_weighted_lufs, splice_stereo_4_speaker_bands, EngineerImportOptions,
    EngineerImportResult, Heal4BandSummary, PriorCodecSignalState, UserImportIntent,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn make_wav(bits: u16, sr: u32, ch0: Vec<f64>) -> UniversalWav {
        UniversalWav {
            channels: 1,
            sample_rate: sr,
            bits_per_sample: bits,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![ch0],
        }
    }

    #[test]
    fn router_dispatches_forensic_heal_equal_depth_and_zero_copy_modes_accurately() {
        let sr = 48_000_u32;
        let n = 48_000_usize;

        // Case 1A: Sub-6-frame mid-note micro-dropout -> ForensicHeal (while sparing 82.41 Hz E2 guitar!)
        let mut guitar_e2 = vec![0.0_f64; n];
        for (i, slot) in guitar_e2.iter_mut().enumerate() {
            let t = (i as f64) / f64::from(sr);
            let env = (-1.6 * t).exp();
            let mut s = 0.0_f64;
            for p in 1..=8_usize {
                let pf = p as f64;
                let fp = 82.406_889 * pf * (1.0 + 0.00018 * pf * pf).sqrt();
                s += (0.26 / pf) * env * (TAU * fp * t).sin();
            }
            *slot = s;
        }
        // Confirm healthy decaying E2 guitar note never false-triggers stationary mains hum
        assert_eq!(detect_stationary_mains_hum_hz(&guitar_e2, 0, sr), None);

        // Punch a 2-hop (480-sample) packet dropout in the middle of the E2 guitar sustain
        let mut dropped = guitar_e2.clone();
        for slot in &mut dropped[18_000..18_480] {
            *slot = 0.0;
        }
        let r_drop =
            route_incoming_audio_asset(&make_wav(24, sr, dropped), IngestPolicy::default());
        assert_eq!(r_drop.mode, IngestMode::ForensicHeal);
        assert!(r_drop.micro_dropout_hops >= 1);

        // Case 1B: Stationary 60 Hz Faraday mains hum -> ForensicHeal
        let hum_sig: Vec<f64> = (0..n)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                0.08 * (TAU * 60.0 * t).sin() + 0.015 * (-2.5 * t).exp() * (TAU * 440.0 * t).sin()
            })
            .collect();
        let r_hum = route_incoming_audio_asset(&make_wav(24, sr, hum_sig), IngestPolicy::default());
        assert_eq!(r_hum.mode, IngestMode::ForensicHeal);
        assert_eq!(r_hum.stationary_mains_hum_hz, Some(60.0));

        // Case 2: Pre-normalized 16-bit imposter (127-LSB quantized steps) -> EqualDepthStudioReRecord
        let imposter: Vec<f64> = (0..n)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                let raw9 = 0.85 * (-1.4 * t).exp() * (TAU * 330.0 * t).sin();
                let coarse_steps = (raw9 * 256.0).round();
                (coarse_steps * 127.0) / 32_768.0
            })
            .collect();
        let r_imp =
            route_incoming_audio_asset(&make_wav(16, sr, imposter), IngestPolicy::default());
        assert_eq!(r_imp.mode, IngestMode::EqualDepthStudioReRecord);
        assert!(r_imp.equal_depth_receipt.is_prenormalized_imposter);

        // Case 3: Clean 24-bit studio note already sitting at -16.0 LUFS -> ZeroJudgmentWaveImageStream
        let clean_raw: Vec<f64> = (0..n)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                let env = (-0.55 * t).exp();
                (1..=6_usize)
                    .map(|p| {
                        let pf = p as f64;
                        (0.22 / pf) * env * (TAU * 261.625_565 * pf * t).sin()
                    })
                    .sum::<f64>()
            })
            .collect();
        let aligned = rerecord_to_equal_depth_studio_canvas(
            &make_wav(24, sr, clean_raw),
            EqualDepthConfig::default(),
        );
        // Quantize to fine 24-bit integer steps so true bits >= 18 and LUFS == -16.0
        let fine_24: Vec<f64> = aligned.out_channels[0]
            .iter()
            .map(|&v| (v * 8_388_607.0).round() / 8_388_608.0)
            .collect();
        let r_zero =
            route_incoming_audio_asset(&make_wav(24, sr, fine_24), IngestPolicy::default());
        assert_eq!(
            r_zero.mode,
            IngestMode::ZeroJudgmentWaveImageStream,
            "Expected ZeroJudgmentWaveImageStream, got {:?}: {}",
            r_zero.mode,
            r_zero.reason
        );
    }

    #[test]
    fn adversarial_ingest_router_clamps_unbounded_sr_for_dropout_detection() {
        // B11: wav.sample_rate = u32::MAX must clamp to 384_000 so micro-dropout detection still fires
        let n = 48_000_usize;
        let mut dropped: Vec<f64> = (0..n)
            .map(|i| 0.35 * (TAU * 440.0 * (i as f64) / 384_000.0).sin())
            .collect();
        for slot in &mut dropped[20_000..23_840] {
            *slot = 0.0;
        }
        let receipt = route_incoming_audio_asset(
            &make_wav(24, u32::MAX, dropped),
            IngestPolicy {
                target_studio_lufs: f64::NAN,
                ..IngestPolicy::default()
            },
        );
        assert_eq!(receipt.mode, IngestMode::ForensicHeal);
        assert!(receipt.micro_dropout_hops >= 1);
    }
}
