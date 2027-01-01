// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stereo physical-vector coordinate domains, automatic zero-knob Fault-Ghost diagnostics,
//! and inter-channel delay-coherent Stage-1 analysis alignment.

use super::AudioArtifact;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Editing coordinate domain for two-channel physical vector canvas operations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelDomain {
    #[default]
    LeftRight,
    MidSideOrthonormal,
    MonoSum,
}

impl ChannelDomain {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LeftRight => "L / R",
            Self::MidSideOrthonormal => "Mid / Side",
            Self::MonoSum => "Mono Sum",
        }
    }
}

/// Surgical edit target channel mask decoupled from headphone monitoring route.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelEditTarget {
    #[default]
    StereoLinked,
    LeftOrMidOnly,
    RightOrSideOnly,
}

impl ChannelEditTarget {
    pub const fn short_label(self, domain: ChannelDomain) -> &'static str {
        match (domain, self) {
            (ChannelDomain::MidSideOrthonormal, Self::StereoLinked) => "M+S",
            (ChannelDomain::MidSideOrthonormal, Self::LeftOrMidOnly) => "MID",
            (ChannelDomain::MidSideOrthonormal, Self::RightOrSideOnly) => "SIDE",
            (_, Self::StereoLinked) => "L+R",
            (_, Self::LeftOrMidOnly) => "L",
            (_, Self::RightOrSideOnly) => "R",
        }
    }

    pub const fn is_single_channel_guarded(self) -> bool {
        !matches!(self, Self::StereoLinked)
    }
}

/// Headphone and studio-monitor routing mode (decoupled from `ChannelEditTarget` to prevent one-ear fatigue).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StereoMonitorRoute {
    #[default]
    TrueStereo,
    SoloTargetToCenter,
    MonoSumCheck,
}

impl StereoMonitorRoute {
    pub const fn label(self) -> &'static str {
        match self {
            Self::TrueStereo => "True Stereo",
            Self::SoloTargetToCenter => "Center Solo",
            Self::MonoSumCheck => "Mono Check",
        }
    }
}

/// Deterministic acoustic fault class surfaced automatically as a clickable Fault Ghost on import.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultGhostKind {
    FlatTopClip,
    MainsHumRail,
    MicroClickImpulse,
    PhaseCancelZone,
    NoiseFloorHaze,
}

impl FaultGhostKind {
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::FlatTopClip => "CLIP",
            Self::MainsHumRail => "HUM",
            Self::MicroClickImpulse => "CLICK",
            Self::PhaseCancelZone => "PHASE",
            Self::NoiseFloorHaze => "HISS",
        }
    }
}

/// Interactive Fault-Ghost overlay item anchored in `(time_s, hz)` coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaultGhostSpan {
    pub id: String,
    pub kind: FaultGhostKind,
    pub start_s: f64,
    pub end_s: f64,
    pub min_hz: f64,
    pub max_hz: f64,
    pub severity_db: f64,
    /// Bitmask: `1 = Left/Mono`, `2 = Right`, `3 = Both`.
    pub channel_mask: u8,
    pub healed: bool,
}

/// Deterministic import-time stereo & fault-separation diagnostic report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StereoFaultScanReport {
    pub is_true_stereo: bool,
    pub interchannel_delay_samples: isize,
    pub polarity_inverted_right: bool,
    pub pearson_r: f64,
    pub dc_offset_left: f64,
    pub dc_offset_right: f64,
    pub detected_mains_hz: Option<f64>,
    pub mains_hum_db: f64,
    pub clipped_sample_count: usize,
    pub micro_click_count: usize,
    pub noise_floor_dbfs: f64,
    pub ghosts: Vec<FaultGhostSpan>,
}

impl Default for StereoFaultScanReport {
    fn default() -> Self {
        Self {
            is_true_stereo: false,
            interchannel_delay_samples: 0,
            polarity_inverted_right: false,
            pearson_r: 1.0,
            dc_offset_left: 0.0,
            dc_offset_right: 0.0,
            detected_mains_hz: None,
            mains_hum_db: -120.0,
            clipped_sample_count: 0,
            micro_click_count: 0,
            noise_floor_dbfs: -96.0,
            ghosts: Vec::new(),
        }
    }
}

#[inline]
pub(crate) fn clean_f64(s: f32) -> f64 {
    if s.is_finite() && f64::from(s).abs() >= 1.0e-15 {
        f64::from(s).clamp(-8.0, 8.0)
    } else {
        0.0
    }
}

fn goertzel_tone_dbfs(samples: &[f32], sample_rate: u32, target_hz: f64) -> f64 {
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    if samples.is_empty() || target_hz <= 10.0 || target_hz >= sr * 0.45 {
        return -140.0;
    }
    let n = samples.len().min(96_000);
    let k = ((n as f64) * target_hz / sr).round();
    let omega = std::f64::consts::TAU * k / (n as f64);
    let coeff = 2.0 * omega.cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    for &raw in &samples[..n] {
        let s0 = clean_f64(raw) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
    let amp = (2.0 * power.sqrt()) / (n as f64);
    if amp > 1.0e-12 {
        (20.0 * amp.log10()).max(-140.0)
    } else {
        -140.0
    }
}

/// Estimate integer inter-channel arrival lag `tau` (`R` delayed behind `L` by `tau` samples)
/// within `[-max_lag, +max_lag]` using energy-normalized cross-correlation + polarity guard.
pub fn estimate_interchannel_lag_and_polarity(
    left: &[f32],
    right: &[f32],
    sample_rate: u32,
) -> (isize, bool, f64) {
    let n = left.len().min(right.len());
    if n < 16 {
        return (0, false, 1.0);
    }
    let max_lag =
        ((f64::from(sample_rate.clamp(8_000, 384_000)) * 0.0015).round() as isize).clamp(4, 128);
    let eval_len = n.min(65_536);
    let stride = (eval_len / 16_384).max(1);

    let corr_at = |lag: isize| -> f64 {
        let (mut ab, mut aa, mut bb) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut i = 0_usize;
        while i < eval_len {
            let r_idx = (i as isize) + lag;
            if r_idx >= 0 && (r_idx as usize) < eval_len {
                let l = clean_f64(left[i]);
                let r = clean_f64(right[r_idx as usize]);
                ab += l * r;
                aa += l * l;
                bb += r * r;
            }
            i += stride;
        }
        let denom = (aa * bb).sqrt();
        if denom > 1.0e-18 {
            (ab / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };

    let zero_r = corr_at(0);
    let mut best_lag = 0_isize;
    let mut best_abs_r = zero_r.abs();
    let mut best_signed_r = zero_r;

    for lag in -max_lag..=max_lag {
        let r = corr_at(lag);
        let bonus = if lag == 0 { 0.025 } else { 0.0 };
        if r.abs() + bonus > best_abs_r {
            best_abs_r = r.abs() + bonus;
            best_lag = lag;
            best_signed_r = r;
        }
    }
    (best_lag, best_signed_r < -0.50, zero_r)
}

/// Scan mono or planar stereo audio for deterministic Fault Ghosts (`Clips`, `50/60 Hz Hum`,
/// `Micro-Clicks`, `Phase-Cancel Zones`, `Noise Floor`) without manual threshold knobs.
pub fn scan_artifact_fault_ghosts(artifact: &AudioArtifact) -> StereoFaultScanReport {
    let sr = artifact.sample_rate.clamp(8_000, 384_000);
    let sr_f = f64::from(sr);
    let nyq = sr_f * 0.5;
    let left = artifact.samples.as_ref();
    let right_opt = artifact.right_samples.as_deref();
    let n = right_opt.map_or(left.len(), |r| left.len().min(r.len()));
    if n == 0 {
        return StereoFaultScanReport::default();
    }
    let dur_s = (n as f64) / sr_f;
    let dc_l: f64 = left[..n].iter().map(|&v| clean_f64(v)).sum::<f64>() / (n as f64);
    let dc_r: f64 = right_opt.map_or(dc_l, |r| {
        r[..n].iter().map(|&v| clean_f64(v)).sum::<f64>() / (n as f64)
    });

    let mut ghosts: Vec<FaultGhostSpan> = Vec::new();
    let mut clipped_count = 0_usize;
    let mut scan_clips = |buf: &[f32], ch_mask: u8| {
        let mut idx = 0_usize;
        while idx < n {
            if clean_f64(buf[idx]).abs() >= 0.995 {
                let start = idx;
                while idx < n && clean_f64(buf[idx]).abs() >= 0.992 {
                    idx += 1;
                }
                let run = idx - start;
                if run >= 2 {
                    clipped_count += run;
                    if ghosts.len() < 24 {
                        let t0 = ((start as f64) / sr_f - 0.002).max(0.0);
                        let t1 = (((idx as f64) / sr_f) + 0.002).min(dur_s);
                        ghosts.push(FaultGhostSpan {
                            id: format!("ghost-clip-{}", ghosts.len() + 1),
                            kind: FaultGhostKind::FlatTopClip,
                            start_s: t0,
                            end_s: t1.max(t0 + 0.004),
                            min_hz: (nyq * 0.18).clamp(800.0, nyq),
                            max_hz: nyq,
                            severity_db: 0.0,
                            channel_mask: ch_mask,
                            healed: false,
                        });
                    }
                }
            } else {
                idx += 1;
            }
        }
    };
    scan_clips(left, if right_opt.is_some() { 1 } else { 3 });
    if let Some(r) = right_opt {
        scan_clips(r, 2);
    }

    let hum50_l = goertzel_tone_dbfs(left, sr, 50.0);
    let hum60_l = goertzel_tone_dbfs(left, sr, 60.0);
    let (hum50, hum60) = if let Some(r) = right_opt {
        (
            hum50_l.max(goertzel_tone_dbfs(r, sr, 50.0)),
            hum60_l.max(goertzel_tone_dbfs(r, sr, 60.0)),
        )
    } else {
        (hum50_l, hum60_l)
    };
    let (grid_hz, grid_db): (f64, f64) = if hum60 >= hum50 {
        (60.0, hum60)
    } else {
        (50.0, hum50)
    };
    let detected_mains_hz = if grid_db > -52.0 {
        ghosts.push(FaultGhostSpan {
            id: "ghost-hum-fundamental".to_owned(),
            kind: FaultGhostKind::MainsHumRail,
            start_s: 0.0,
            end_s: dur_s,
            min_hz: (grid_hz - 10.0).max(20.0),
            max_hz: (grid_hz * 3.1).min(nyq),
            severity_db: grid_db,
            channel_mask: 3,
            healed: false,
        });
        Some(grid_hz)
    } else {
        None
    };

    let win = (sr as usize / 50).max(64);
    let mut win_rms_db: Vec<f64> = Vec::new();
    let mut click_count = 0_usize;
    let mut w0 = 0_usize;
    while w0 + 4 < n {
        let w1 = (w0 + win).min(n);
        let (mut sum_sq, mut max_d2, mut spike_idx) = (0.0_f64, 0.0_f64, w0);
        for i in (w0 + 1)..(w1 - 1) {
            let x_prev = clean_f64(left[i - 1]);
            let x_cur = clean_f64(left[i]);
            let x_next = clean_f64(left[i + 1]);
            sum_sq += x_cur * x_cur;
            let d2 = (x_next - 2.0 * x_cur + x_prev).abs();
            if d2 > max_d2 {
                max_d2 = d2;
                spike_idx = i;
            }
        }
        let rms = (sum_sq / ((w1 - w0).max(1) as f64)).sqrt();
        if rms > 1.0e-7 {
            win_rms_db.push((20.0 * rms.log10()).max(-120.0));
        }
        if max_d2 > 0.55 && max_d2 > rms * 11.5 {
            click_count += 1;
            if ghosts.len() < 30 {
                let tc = (spike_idx as f64) / sr_f;
                ghosts.push(FaultGhostSpan {
                    id: format!("ghost-click-{click_count}"),
                    kind: FaultGhostKind::MicroClickImpulse,
                    start_s: (tc - 0.004).max(0.0),
                    end_s: (tc + 0.004).min(dur_s),
                    min_hz: (nyq * 0.12).clamp(600.0, nyq),
                    max_hz: nyq,
                    severity_db: (20.0 * max_d2.log10()).clamp(-36.0, 0.0),
                    channel_mask: 1,
                    healed: false,
                });
            }
        }
        w0 = w1;
    }

    win_rms_db.sort_by(|a, b| a.total_cmp(b));
    let noise_floor_dbfs = if win_rms_db.is_empty() {
        -96.0
    } else {
        win_rms_db[win_rms_db.len() / 10]
    };
    if noise_floor_dbfs > -54.0 {
        ghosts.push(FaultGhostSpan {
            id: "ghost-hiss-floor".to_owned(),
            kind: FaultGhostKind::NoiseFloorHaze,
            start_s: 0.0,
            end_s: dur_s,
            min_hz: (nyq * 0.35).clamp(2_500.0, nyq),
            max_hz: nyq,
            severity_db: noise_floor_dbfs,
            channel_mask: 3,
            healed: false,
        });
    }

    let (lag, pol_inv, pearson_r) = if let Some(r) = right_opt {
        let (lag_s, inv, r0) = estimate_interchannel_lag_and_polarity(left, r, sr);
        if r0 < -0.15 {
            ghosts.push(FaultGhostSpan {
                id: "ghost-phase-cancel".to_owned(),
                kind: FaultGhostKind::PhaseCancelZone,
                start_s: 0.0,
                end_s: dur_s,
                min_hz: 60.0,
                max_hz: (nyq * 0.6).max(1_200.0),
                severity_db: r0 * 20.0,
                channel_mask: 3,
                healed: false,
            });
        }
        (lag_s, inv, r0)
    } else {
        (0, false, 1.0)
    };

    StereoFaultScanReport {
        is_true_stereo: right_opt.is_some(),
        interchannel_delay_samples: lag,
        polarity_inverted_right: pol_inv,
        pearson_r,
        dc_offset_left: dc_l,
        dc_offset_right: dc_r,
        detected_mains_hz,
        mains_hum_db: grid_db,
        clipped_sample_count: clipped_count,
        micro_click_count: click_count,
        noise_floor_dbfs,
        ghosts,
    }
}

/// Build a delay-aligned, polarity-coherent mono analysis feed for Stage 1 physical cue extraction
/// so ORTF / spaced-pair stereo inputs never suffer high-frequency comb-filter notches.
pub fn build_coherent_stage1_analysis_mono(
    artifact: &AudioArtifact,
) -> (Arc<[f32]>, StereoFaultScanReport) {
    let scan = scan_artifact_fault_ghosts(artifact);
    let Some(right) = artifact.right_samples.as_deref() else {
        return (Arc::clone(&artifact.samples), scan);
    };
    let left = artifact.samples.as_ref();
    let n = left.len().min(right.len());
    let lag = scan.interchannel_delay_samples;
    let sign = if scan.polarity_inverted_right {
        -1.0_f64
    } else {
        1.0_f64
    };

    let mut coherent = Vec::with_capacity(n);
    for (i, &l_sample) in left.iter().enumerate().take(n) {
        let l = clean_f64(l_sample) - scan.dc_offset_left;
        let r_idx = ((i as isize) + lag).clamp(0, (n.saturating_sub(1)) as isize) as usize;
        let r_aligned = (clean_f64(right[r_idx]) - scan.dc_offset_right) * sign;
        coherent.push((0.5 * (l + r_aligned)) as f32);
    }
    (Arc::from(coherent), scan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_session::AudioOrigin;

    #[test]
    fn fault_ghost_scanner_detects_clips_60hz_hum_and_ortf_interchannel_delay() {
        let sr = 48_000_u32;
        let n = 24_000_usize;
        let delay = 19_usize;
        let mut left = Vec::with_capacity(n);
        let mut right = vec![0.0_f32; n];
        for i in 0..n {
            let t = (i as f64) / (sr as f64);
            let sig = 0.45 * (std::f64::consts::TAU * 440.0 * t).sin()
                + 0.04 * (std::f64::consts::TAU * 60.0 * t).sin();
            left.push(sig as f32);
            if i + delay < n {
                right[i + delay] = (0.45 * (std::f64::consts::TAU * 440.0 * t).sin()) as f32;
            }
        }
        for s in &mut left[4_000..4_016] {
            *s = 1.0;
        }
        let art = AudioArtifact::new_stereo(
            1,
            AudioOrigin::OriginalSource,
            sr,
            left,
            right,
            None,
            "test-stereo".to_owned(),
        )
        .expect("valid stereo artifact");
        let (coherent, scan) = build_coherent_stage1_analysis_mono(&art);
        assert_eq!(coherent.len(), n);
        assert!(scan.is_true_stereo);
        assert_eq!(scan.interchannel_delay_samples, delay as isize);
        assert_eq!(scan.detected_mains_hz, Some(60.0));
        assert!(scan.clipped_sample_count >= 16);
        assert!(scan
            .ghosts
            .iter()
            .any(|g| g.kind == FaultGhostKind::FlatTopClip));
        assert!(scan
            .ghosts
            .iter()
            .any(|g| g.kind == FaultGhostKind::MainsHumRail));
    }
}
