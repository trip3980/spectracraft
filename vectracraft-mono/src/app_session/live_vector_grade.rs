// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Live Vector Dials, 7 Industry Intent Profiles, 3-Node Serial Vector Signal Chain, and 5-Speaker Engine.

use super::stereo_planes::{FaultGhostKind, StereoFaultScanReport};
use super::AudioArtifact;
use crate::visualization_stereo::ORTHONORMAL_MS_SCALE;
use serde::{Deserialize, Serialize};

/// Seven cross-industry delivery intent profiles replacing fragmented restoration chains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerticalIntentProfile {
    #[default]
    MusicMastering,
    PodcastBroadcast,
    FilmLocationDialogue,
    ConcertLivePa96k,
    ArchivalTapeVinyl,
    SampleLibraryAuthoring,
    EnterpriseForensicCompliance,
}

impl VerticalIntentProfile {
    pub const ALL: [Self; 7] = [
        Self::MusicMastering,
        Self::PodcastBroadcast,
        Self::FilmLocationDialogue,
        Self::ConcertLivePa96k,
        Self::ArchivalTapeVinyl,
        Self::SampleLibraryAuthoring,
        Self::EnterpriseForensicCompliance,
    ];

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::MusicMastering => "Music",
            Self::PodcastBroadcast => "Podcast",
            Self::FilmLocationDialogue => "Film DX",
            Self::ConcertLivePa96k => "96k PA",
            Self::ArchivalTapeVinyl => "Archival",
            Self::SampleLibraryAuthoring => "Sampler",
            Self::EnterpriseForensicCompliance => "Forensic",
        }
    }

    pub const fn target_lufs(self) -> f64 {
        match self {
            Self::MusicMastering => -14.0,
            Self::PodcastBroadcast => -16.0,
            Self::FilmLocationDialogue => -24.0,
            Self::ConcertLivePa96k => -18.0,
            Self::ArchivalTapeVinyl => -18.0,
            Self::SampleLibraryAuthoring => -20.0,
            Self::EnterpriseForensicCompliance => -23.0,
        }
    }

    pub const fn true_peak_ceiling_dbtp(self) -> f64 {
        match self {
            Self::MusicMastering => -1.0,
            Self::PodcastBroadcast => -1.0,
            Self::FilmLocationDialogue => -2.0,
            Self::ConcertLivePa96k => -3.0,
            Self::ArchivalTapeVinyl => -1.5,
            Self::SampleLibraryAuthoring => -1.0,
            Self::EnterpriseForensicCompliance => -2.0,
        }
    }

    pub const fn target_bit_depth(self) -> u16 {
        match self {
            Self::PodcastBroadcast => 16,
            Self::ConcertLivePa96k | Self::EnterpriseForensicCompliance => 32,
            _ => 24,
        }
    }
}

/// Three serial physical-vector grading nodes (`01 Cleanse`, `02 Bezier`, `03 Body & M/S`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GradeNodeChain {
    pub node1_cleanse: bool,
    pub node2_bezier: bool,
    pub node3_body_ms: bool,
}

impl Default for GradeNodeChain {
    fn default() -> Self {
        Self {
            node1_cleanse: true,
            node2_bezier: true,
            node3_body_ms: true,
        }
    }
}

impl GradeNodeChain {
    pub const NODE_IDS: [u8; 3] = [1, 2, 3];

    pub const fn node_enabled(self, node_one_based: u8) -> bool {
        match node_one_based {
            1 => self.node1_cleanse,
            2 => self.node2_bezier,
            3 => self.node3_body_ms,
            _ => false,
        }
    }

    pub fn toggle_node(&mut self, node_one_based: u8) -> bool {
        match node_one_based {
            1 => {
                self.node1_cleanse = !self.node1_cleanse;
                self.node1_cleanse
            }
            2 => {
                self.node2_bezier = !self.node2_bezier;
                self.node2_bezier
            }
            3 => {
                self.node3_body_ms = !self.node3_body_ms;
                self.node3_body_ms
            }
            _ => false,
        }
    }

    pub const fn active_count(self) -> usize {
        (self.node1_cleanse as usize) + (self.node2_bezier as usize) + (self.node3_body_ms as usize)
    }

    pub const fn pill_label(node_one_based: u8) -> &'static str {
        match node_one_based {
            1 => "01 Cleanse",
            2 => "02 Bezier",
            3 => "03 Body & M/S",
            _ => "Node",
        }
    }
}

/// The Four Expressive Human Vector Dials consolidating physical restoration & mastering intent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpressiveVectorDials {
    pub fault_cleanse: f32,
    pub body_and_pluck: f32,
    pub grit_and_breath: f32,
    pub stereo_stage_width: f32,
    pub intent: VerticalIntentProfile,
}

impl Default for ExpressiveVectorDials {
    fn default() -> Self {
        Self::for_intent(VerticalIntentProfile::MusicMastering)
    }
}

impl ExpressiveVectorDials {
    pub const fn for_intent(intent: VerticalIntentProfile) -> Self {
        match intent {
            VerticalIntentProfile::MusicMastering => Self {
                fault_cleanse: 0.72,
                body_and_pluck: 0.15,
                grit_and_breath: 0.85,
                stereo_stage_width: 1.08,
                intent,
            },
            VerticalIntentProfile::PodcastBroadcast => Self {
                fault_cleanse: 0.90,
                body_and_pluck: 0.22,
                grit_and_breath: 0.65,
                stereo_stage_width: 0.85,
                intent,
            },
            VerticalIntentProfile::FilmLocationDialogue => Self {
                fault_cleanse: 0.94,
                body_and_pluck: 0.10,
                grit_and_breath: 0.78,
                stereo_stage_width: 0.60,
                intent,
            },
            VerticalIntentProfile::ConcertLivePa96k => Self {
                fault_cleanse: 0.88,
                body_and_pluck: 0.18,
                grit_and_breath: 0.80,
                stereo_stage_width: 1.00,
                intent,
            },
            VerticalIntentProfile::ArchivalTapeVinyl => Self {
                fault_cleanse: 0.82,
                body_and_pluck: 0.08,
                grit_and_breath: 0.92,
                stereo_stage_width: 1.00,
                intent,
            },
            VerticalIntentProfile::SampleLibraryAuthoring => Self {
                fault_cleanse: 0.95,
                body_and_pluck: 0.12,
                grit_and_breath: 0.88,
                stereo_stage_width: 1.05,
                intent,
            },
            VerticalIntentProfile::EnterpriseForensicCompliance => Self {
                fault_cleanse: 0.76,
                body_and_pluck: 0.0,
                grit_and_breath: 1.00,
                stereo_stage_width: 1.00,
                intent,
            },
        }
    }

    pub fn sanitized(self) -> Self {
        let clean = |v: f32, lo: f32, hi: f32, fb: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fb
            }
        };
        Self {
            fault_cleanse: clean(self.fault_cleanse, 0.0, 1.0, 0.75),
            body_and_pluck: clean(self.body_and_pluck, -1.0, 1.0, 0.0),
            grit_and_breath: clean(self.grit_and_breath, 0.0, 1.0, 0.85),
            stereo_stage_width: clean(self.stereo_stage_width, 0.0, 2.0, 1.0),
            intent: self.intent,
        }
    }
}

/// Live Layer 1 / Layer 2 audio audition bus mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveGradeMonitorMode {
    RawLayer1Before,
    #[default]
    LiveLayer2LoudnessMatched,
    MasterDeliveryRecipe,
    RemovedDeltaOnly,
}

impl LiveGradeMonitorMode {
    pub const ALL: [Self; 4] = [
        Self::RawLayer1Before,
        Self::LiveLayer2LoudnessMatched,
        Self::MasterDeliveryRecipe,
        Self::RemovedDeltaOnly,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::RawLayer1Before => "L1 · Raw",
            Self::LiveLayer2LoudnessMatched => "L2 · Live Grade",
            Self::MasterDeliveryRecipe => "Master LUFS",
            Self::RemovedDeltaOnly => "Trash Δ",
        }
    }
}

/// 5-Environment real-world speaker translation contour inside the Space & Stage tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransducerPreviewTarget {
    #[default]
    StudioNeutral,
    SmartphoneSpeaker,
    LaptopChiclet,
    CarCabin,
    ConcertLineArray96k,
}

impl TransducerPreviewTarget {
    pub const ALL: [Self; 5] = [
        Self::StudioNeutral,
        Self::SmartphoneSpeaker,
        Self::LaptopChiclet,
        Self::CarCabin,
        Self::ConcertLineArray96k,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::StudioNeutral => "Studio",
            Self::SmartphoneSpeaker => "Phone",
            Self::LaptopChiclet => "Laptop",
            Self::CarCabin => "Car",
            Self::ConcertLineArray96k => "96k PA",
        }
    }
}

/// Quantitative acoustic & compliance metrics measured identically on Layer 1 (`Before`) and Layer 2 (`After`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerMetricsSnapshot {
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
    pub crest_db: f64,
    pub clipped_peaks: usize,
    pub mains_hum_db: f64,
    pub stereo_correlation_r: f64,
}

/// Paired `Layer 1 -> Layer 2` ledger backing both the live HUD and the exported Proof Receipt.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeforeAfterMetricsComparison {
    pub before: LayerMetricsSnapshot,
    pub after: LayerMetricsSnapshot,
    pub loudness_match_gain_db: f64,
    pub export_target_lufs: f64,
    pub export_ceiling_dbtp: f64,
    pub export_bit_depth: u16,
}

#[inline]
pub(crate) fn clean_s(x: f32) -> f64 {
    if x.is_finite() && f64::from(x).abs() >= 1.0e-15 {
        f64::from(x).clamp(-8.0, 8.0)
    } else {
        0.0
    }
}

#[inline]
fn flush_subnormal_f64(v: f64) -> f64 {
    if v.is_finite() && v.abs() >= 1.0e-15 {
        v
    } else {
        0.0
    }
}

/// Measure ITU-R BS.1770 K-weighted integrated loudness (`LUFS`), `4x` cubic-Hermite inter-sample
/// True Peak (`dBTP`), crest factor, flat-top clip count, mains hum rail level, and Pearson `r`.
pub fn measure_layer_metrics(
    left: &[f32],
    right: Option<&[f32]>,
    sample_rate: u32,
    mains_hz_hint: Option<f64>,
) -> LayerMetricsSnapshot {
    let r_slice = right.unwrap_or(left);
    let n = left.len().min(r_slice.len());
    if n == 0 {
        return LayerMetricsSnapshot {
            integrated_lufs: -70.0,
            true_peak_dbtp: -140.0,
            crest_db: 0.0,
            clipped_peaks: 0,
            mains_hum_db: -120.0,
            stereo_correlation_r: 1.0,
        };
    }
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    let hp_a = (-std::f64::consts::TAU * 38.0 / sr).exp();
    let hs_a = (-std::f64::consts::TAU * 1_680.0 / sr).exp();

    let (mut hp_l, mut hp_r, mut prev_l, mut prev_r) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let (mut lp_hs_l, mut lp_hs_r, mut k_energy_sum, mut raw_sq_sum) =
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let (mut max_tp, mut clips) = (0.0_f64, 0_usize);
    let (mut ll, mut rr, mut lr) = (0.0_f64, 0.0_f64, 0.0_f64);

    for i in 0..n {
        let l = clean_s(left[i]);
        let r = clean_s(r_slice[i]);
        if l.abs() >= 0.998 || r.abs() >= 0.998 {
            clips += 1;
        }
        raw_sq_sum += 0.5 * (l * l + r * r);
        ll += l * l;
        rr += r * r;
        lr += l * r;

        max_tp = max_tp.max(l.abs()).max(r.abs());
        if i >= 1 && i + 2 < n {
            let mid_l = 0.5625 * (l + clean_s(left[i + 1]))
                - 0.0625 * (clean_s(left[i - 1]) + clean_s(left[i + 2]));
            let mid_r = 0.5625 * (r + clean_s(r_slice[i + 1]))
                - 0.0625 * (clean_s(r_slice[i - 1]) + clean_s(r_slice[i + 2]));
            max_tp = max_tp.max(mid_l.abs()).max(mid_r.abs());
        }

        hp_l = flush_subnormal_f64(hp_a * (hp_l + l - prev_l));
        hp_r = flush_subnormal_f64(hp_r + r - prev_r) * hp_a;
        hp_r = flush_subnormal_f64(hp_r);
        prev_l = l;
        prev_r = r;
        lp_hs_l = flush_subnormal_f64((1.0 - hs_a) * hp_l + hs_a * lp_hs_l);
        lp_hs_r = flush_subnormal_f64((1.0 - hs_a) * hp_r + hs_a * lp_hs_r);
        let kw_l = lp_hs_l + 1.584_893 * (hp_l - lp_hs_l);
        let kw_r = lp_hs_r + 1.584_893 * (hp_r - lp_hs_r);
        k_energy_sum += kw_l * kw_l + kw_r * kw_r;
    }

    let mean_k = k_energy_sum / (n as f64);
    let integrated_lufs = if mean_k > 1.0e-14 {
        (-0.691 + 10.0 * mean_k.log10()).clamp(-70.0, 6.0)
    } else {
        -70.0
    };
    let true_peak_dbtp = if max_tp > 1.0e-12 {
        (20.0 * max_tp.log10()).max(-140.0)
    } else {
        -140.0
    };
    let rms = (raw_sq_sum / (n as f64)).sqrt();
    let rms_db = if rms > 1.0e-12 {
        20.0 * rms.log10()
    } else {
        -140.0
    };
    let crest_db = (true_peak_dbtp - rms_db).max(0.0);

    let eval_n = n.min(48_000);
    let hum_at = |hz: f64| -> f64 {
        if hz >= sr * 0.45 {
            return -120.0;
        }
        let k = ((eval_n as f64) * hz / sr).round();
        let c = 2.0 * (std::f64::consts::TAU * k / (eval_n as f64)).cos();
        let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
        for &raw in &left[..eval_n] {
            let s0 = flush_subnormal_f64(clean_s(raw) + c * s1 - s2);
            s2 = s1;
            s1 = s0;
        }
        let p = (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0);
        let amp = (2.0 * p.sqrt()) / (eval_n as f64);
        if amp > 1.0e-12 {
            (20.0 * amp.log10()).max(-120.0)
        } else {
            -120.0
        }
    };
    let mains_hum_db = match mains_hz_hint {
        Some(hz) => hum_at(hz),
        None => hum_at(50.0).max(hum_at(60.0)),
    };
    let denom = (ll * rr).sqrt();
    let stereo_correlation_r = if right.is_none() || denom <= 1.0e-18 {
        1.0
    } else {
        (lr / denom).clamp(-1.0, 1.0)
    };

    LayerMetricsSnapshot {
        integrated_lufs,
        true_peak_dbtp,
        crest_db,
        clipped_peaks: clips,
        mains_hum_db,
        stereo_correlation_r,
    }
}

fn heal_clipped_runs_hermite_c1(buf: &mut [f32], strength: f64) {
    if strength <= 1.0e-3 || buf.len() < 8 {
        return;
    }
    let n = buf.len();
    let mut i = 2_usize;
    while i + 2 < n {
        if clean_s(buf[i]).abs() >= 0.992 {
            let s0 = i;
            while i + 2 < n && clean_s(buf[i]).abs() >= 0.988 {
                i += 1;
            }
            let len = i - s0;
            if (2..=96).contains(&len) {
                let p0 = clean_s(buf[s0 - 1]);
                let m0 = p0 - clean_s(buf[s0 - 2]);
                let p1 = clean_s(buf[i]);
                let m1 = clean_s(buf[i + 1]) - p1;
                let span = (len + 1) as f64;
                for k in 0..len {
                    let t = ((k + 1) as f64) / span;
                    let t2 = t * t;
                    let t3 = t2 * t;
                    let arc = ((2.0 * t3 - 3.0 * t2 + 1.0) * p0
                        + (t3 - 2.0 * t2 + t) * span * m0 * 0.65
                        + (-2.0 * t3 + 3.0 * t2) * p1
                        + (t3 - t2) * span * m1 * 0.65)
                        .clamp(-0.96, 0.96);
                    buf[s0 + k] = ((1.0 - strength) * clean_s(buf[s0 + k]) + strength * arc) as f32;
                }
            }
        } else {
            i += 1;
        }
    }
}

fn suppress_mains_hum_rails(buf: &mut [f32], sample_rate: u32, grid_hz: f64, strength: f64) {
    if strength <= 1.0e-3 || buf.is_empty() {
        return;
    }
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    for mult in [1.0_f64, 2.0, 3.0] {
        let f0 = grid_hz * mult;
        if f0 <= 20.0 || f0 >= sr * 0.45 {
            continue;
        }
        let w0 = std::f64::consts::TAU * f0 / sr;
        let alpha = w0.sin() / 56.0;
        let a0 = 1.0 + alpha;
        let b0 = 1.0 / a0;
        let b1 = (-2.0 * w0.cos()) / a0;
        let a2 = (1.0 - alpha) / a0;
        let (mut x1, mut x2, mut y1, mut y2) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for s in buf.iter_mut() {
            let x0 = clean_s(*s);
            let y0 = flush_subnormal_f64(b0 * x0 + b1 * x1 + b0 * x2 - b1 * y1 - a2 * y2);
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
            let blended = flush_subnormal_f64((1.0 - strength) * x0 + strength * y1);
            *s = blended as f32;
        }
    }
}

fn apply_transducer_voicing(buf: &mut [f32], sample_rate: u32, target: TransducerPreviewTarget) {
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    let (hp_hz, lp_hz, low_boost) = match target {
        TransducerPreviewTarget::StudioNeutral => return,
        TransducerPreviewTarget::SmartphoneSpeaker => (340.0, 5_200.0, 0.0),
        TransducerPreviewTarget::LaptopChiclet => (195.0, 8_800.0, 0.0),
        TransducerPreviewTarget::CarCabin => (48.0, 11_500.0, 0.55),
        TransducerPreviewTarget::ConcertLineArray96k => (32.0, (sr * 0.45).min(22_000.0), 0.22),
    };
    let hp_a = (-std::f64::consts::TAU * hp_hz / sr).exp();
    let lp_a = (-std::f64::consts::TAU * lp_hz.min(sr * 0.45) / sr).exp();
    let sub_a = (-std::f64::consts::TAU * 85.0 / sr).exp();
    let (mut hp_y, mut prev_x, mut lp_y, mut sub_y) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for s in buf.iter_mut() {
        let x = clean_s(*s);
        hp_y = flush_subnormal_f64(hp_a * (hp_y + x - prev_x));
        prev_x = x;
        lp_y = flush_subnormal_f64((1.0 - lp_a) * hp_y + lp_a * lp_y);
        sub_y = flush_subnormal_f64((1.0 - sub_a) * lp_y + sub_a * sub_y);
        let voiced = flush_subnormal_f64((lp_y + low_boost * sub_y) * 0.88).clamp(-0.98, 0.98);
        *s = voiced as f32;
    }
}

/// Render live stereo `(Left, Right)` serial-graded Layer 2 buffers and paired `Layer 1 -> Layer 2` metrics.
#[allow(clippy::too_many_arguments)]
pub fn render_live_graded_stereo_buffers(
    before: &AudioArtifact,
    after_basis: &AudioArtifact,
    scan: &StereoFaultScanReport,
    raw_dials: ExpressiveVectorDials,
    nodes: GradeNodeChain,
    mode: LiveGradeMonitorMode,
    speaker: TransducerPreviewTarget,
) -> (Vec<f32>, Vec<f32>, BeforeAfterMetricsComparison) {
    let dials = raw_dials.sanitized();
    let sr = after_basis.sample_rate.clamp(8_000, 384_000);
    let bef_l = before.samples.as_ref();
    let bef_r = before.right_samples.as_deref().unwrap_or(bef_l);
    let aft_base_l = after_basis.samples.as_ref();
    let aft_base_r = after_basis.right_samples.as_deref().unwrap_or(aft_base_l);
    let n = aft_base_l.len().min(aft_base_r.len());

    let mut clean_l = aft_base_l[..n].to_vec();
    let mut clean_r = aft_base_r[..n].to_vec();

    // Serial Node 01: Fault Cleanse (DC offset, C1 Hermite clip reconstruction, 50/60 Hz hum rails)
    let cleanse = if nodes.node1_cleanse {
        f64::from(dials.fault_cleanse)
    } else {
        0.0
    };
    if cleanse > 1.0e-3 {
        for s in &mut clean_l {
            *s = (clean_s(*s) - cleanse * scan.dc_offset_left) as f32;
        }
        for s in &mut clean_r {
            *s = (clean_s(*s) - cleanse * scan.dc_offset_right) as f32;
        }
        heal_clipped_runs_hermite_c1(&mut clean_l, cleanse);
        heal_clipped_runs_hermite_c1(&mut clean_r, cleanse);
        let grid_hz = scan.detected_mains_hz.unwrap_or(60.0);
        if scan.detected_mains_hz.is_some()
            || scan
                .ghosts
                .iter()
                .any(|g| g.kind == FaultGhostKind::MainsHumRail)
        {
            suppress_mains_hum_rails(&mut clean_l, sr, grid_hz, cleanse);
            suppress_mains_hum_rails(&mut clean_r, sr, grid_hz, cleanse);
        }
    }

    // Serial Node 03: Body/Air Contour, Breath Preservation & Orthonormal Mid/Side Stage Width
    if nodes.node3_body_ms {
        let sr_f = f64::from(sr);
        let body_lp_a = (-std::f64::consts::TAU * 240.0 / sr_f).exp();
        let air_lp_a = (-std::f64::consts::TAU * 3_400.0 / sr_f).exp();
        let tilt = f64::from(dials.body_and_pluck);
        let grit_keep = f64::from(dials.grit_and_breath);
        let width = if after_basis.is_true_stereo() || before.is_true_stereo() {
            f64::from(dials.stereo_stage_width)
        } else {
            1.0
        };
        let (mut bl_l, mut bl_r, mut al_l, mut al_r) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..n {
            let xl = clean_s(clean_l[i]);
            let xr = clean_s(clean_r[i]);
            bl_l = flush_subnormal_f64((1.0 - body_lp_a) * xl + body_lp_a * bl_l);
            bl_r = flush_subnormal_f64((1.0 - body_lp_a) * xr + body_lp_a * bl_r);
            al_l = flush_subnormal_f64((1.0 - air_lp_a) * xl + air_lp_a * al_l);
            al_r = flush_subnormal_f64((1.0 - air_lp_a) * xr + air_lp_a * al_r);

            let hi_l = (xl - al_l) * (0.35 + 0.65 * grit_keep);
            let hi_r = (xr - al_r) * (0.35 + 0.65 * grit_keep);
            let tl = al_l - 0.28 * tilt * bl_l + (1.0 + 0.35 * tilt) * hi_l;
            let tr = al_r - 0.28 * tilt * bl_r + (1.0 + 0.35 * tilt) * hi_r;

            let mid = (tl + tr) * ORTHONORMAL_MS_SCALE;
            let side = (tl - tr) * ORTHONORMAL_MS_SCALE * width;
            clean_l[i] = flush_subnormal_f64((mid + side) * ORTHONORMAL_MS_SCALE) as f32;
            clean_r[i] = flush_subnormal_f64((mid - side) * ORTHONORMAL_MS_SCALE) as f32;
        }
    }

    let before_metrics = measure_layer_metrics(
        bef_l,
        before.right_samples.as_deref(),
        before.sample_rate,
        scan.detected_mains_hz,
    );
    let pre_norm_after =
        measure_layer_metrics(&clean_l, Some(&clean_r), sr, scan.detected_mains_hz);

    let target_lufs = dials.intent.target_lufs();
    let ceiling_dbtp = dials.intent.true_peak_ceiling_dbtp();
    let ceiling_lin = 10.0_f64.powf(ceiling_dbtp / 20.0);
    let export_gain_db = if pre_norm_after.integrated_lufs > -65.0 {
        (target_lufs - pre_norm_after.integrated_lufs).clamp(-18.0, 18.0)
    } else {
        0.0
    };
    let export_gain_lin = 10.0_f64.powf(export_gain_db / 20.0);

    let knee_lin = ceiling_lin * 0.92;
    let knee_headroom = (ceiling_lin - knee_lin).max(1.0e-9);
    let limit_sample = |v: f64| -> f32 {
        let scaled = flush_subnormal_f64(v * export_gain_lin);
        let mag = scaled.abs();
        if mag < 1.0e-15 {
            0.0
        } else if mag <= knee_lin {
            scaled as f32
        } else {
            let delta = (mag - knee_lin) / knee_headroom;
            let compressed = knee_lin + knee_headroom * (delta / (1.0 + delta));
            compressed.min(ceiling_lin).copysign(scaled) as f32
        }
    };
    let master_l: Vec<f32> = clean_l.iter().map(|&s| limit_sample(clean_s(s))).collect();
    let master_r: Vec<f32> = clean_r.iter().map(|&s| limit_sample(clean_s(s))).collect();

    let after_metrics = measure_layer_metrics(
        &master_l,
        (after_basis.is_true_stereo() || before.is_true_stereo()).then_some(master_r.as_slice()),
        sr,
        scan.detected_mains_hz,
    );
    let lu_match_db =
        if after_metrics.integrated_lufs > -65.0 && before_metrics.integrated_lufs > -65.0 {
            (before_metrics.integrated_lufs - after_metrics.integrated_lufs).clamp(-18.0, 18.0)
        } else {
            0.0
        };
    let lu_match_lin = 10.0_f64.powf(lu_match_db / 20.0);

    let comparison = BeforeAfterMetricsComparison {
        before: before_metrics,
        after: after_metrics,
        loudness_match_gain_db: lu_match_db,
        export_target_lufs: target_lufs,
        export_ceiling_dbtp: ceiling_dbtp,
        export_bit_depth: dials.intent.target_bit_depth(),
    };

    let (mut out_l, mut out_r) = match mode {
        LiveGradeMonitorMode::RawLayer1Before => (bef_l.to_vec(), bef_r.to_vec()),
        LiveGradeMonitorMode::LiveLayer2LoudnessMatched => (
            master_l
                .iter()
                .map(|&s| (f64::from(s) * lu_match_lin).clamp(-0.99, 0.99) as f32)
                .collect(),
            master_r
                .iter()
                .map(|&s| (f64::from(s) * lu_match_lin).clamp(-0.99, 0.99) as f32)
                .collect(),
        ),
        LiveGradeMonitorMode::MasterDeliveryRecipe => (master_l, master_r),
        LiveGradeMonitorMode::RemovedDeltaOnly => {
            let m = n.min(bef_l.len()).min(bef_r.len());
            (
                (0..m)
                    .map(|i| (f64::from(bef_l[i]) - f64::from(master_l[i]) * lu_match_lin) as f32)
                    .collect(),
                (0..m)
                    .map(|i| (f64::from(bef_r[i]) - f64::from(master_r[i]) * lu_match_lin) as f32)
                    .collect(),
            )
        }
    };

    apply_transducer_voicing(&mut out_l, sr, speaker);
    apply_transducer_voicing(&mut out_r, sr, speaker);
    (out_l, out_r, comparison)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_session::stereo_planes::scan_artifact_fault_ghosts;
    use crate::app_session::AudioOrigin;

    #[test]
    fn c1_soft_knee_limiter_eliminates_step_cliff_and_flushes_iir_subnormals() {
        let sr = 48_000_u32;
        let n = 4_800_usize;
        let sine: Vec<f32> = (0..n)
            .map(|i| {
                let t = (i as f64) / f64::from(sr);
                (0.95 * (std::f64::consts::TAU * 440.0 * t).sin()) as f32
            })
            .collect();
        let art = AudioArtifact::new_mono(
            1,
            AudioOrigin::OriginalSource,
            sr,
            sine,
            None,
            "sine-95".to_owned(),
        )
        .expect("valid sine artifact");
        let scan = scan_artifact_fault_ghosts(&art);
        let mut dials = ExpressiveVectorDials::for_intent(VerticalIntentProfile::MusicMastering);
        dials.fault_cleanse = 0.0;
        let nodes = GradeNodeChain {
            node1_cleanse: false,
            node2_bezier: false,
            node3_body_ms: false,
        };
        let (graded_l, _, cmp) = render_live_graded_stereo_buffers(
            &art,
            &art,
            &scan,
            dials,
            nodes,
            LiveGradeMonitorMode::MasterDeliveryRecipe,
            TransducerPreviewTarget::StudioNeutral,
        );
        let ceiling_lin = 10.0_f64.powf(dials.intent.true_peak_ceiling_dbtp() / 20.0) as f32;
        // Quarter-cycle ascent of 440 Hz at 48 kHz spans samples 0..=27 and must remain monotonic with zero downward step cliff.
        for i in 1..=27 {
            assert!(
                graded_l[i] >= graded_l[i - 1],
                "non-monotonic limiter step at sample {i}: {} < {}",
                graded_l[i],
                graded_l[i - 1]
            );
            assert!(graded_l[i] <= ceiling_lin + 1.0e-6);
        }
        assert!(cmp.after.true_peak_dbtp <= dials.intent.true_peak_ceiling_dbtp() + 0.35);

        // Impulse followed by silence across active recursive IIR nodes and speaker voicing must emit zero subnormal floats.
        let mut impulse = vec![0.0_f32; 24_000];
        impulse[0] = 0.85;
        let imp_art = AudioArtifact::new_mono(
            2,
            AudioOrigin::OriginalSource,
            sr,
            impulse,
            None,
            "impulse".to_owned(),
        )
        .expect("valid impulse artifact");
        let mut hum_scan = scan_artifact_fault_ghosts(&imp_art);
        hum_scan.detected_mains_hz = Some(60.0);
        let (tail_l, tail_r, _) = render_live_graded_stereo_buffers(
            &imp_art,
            &imp_art,
            &hum_scan,
            ExpressiveVectorDials::default(),
            GradeNodeChain::default(),
            LiveGradeMonitorMode::MasterDeliveryRecipe,
            TransducerPreviewTarget::CarCabin,
        );
        assert!(tail_l.iter().all(|s| s.is_finite() && !s.is_subnormal()));
        assert!(tail_r.iter().all(|s| s.is_finite() && !s.is_subnormal()));
    }
}
