// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Offline instrument, microphone, and acoustic surface catalogs, peer-reviewed room
//! and body acoustic physics, studio calculators, loose reference profiles,
//! single-source reference shape extraction, Rosetta 204 signature bank, and
//! first-launch universal codec + sample-library auto-discovery for VectraCraft.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
pub use vx_core::{digest, dsp, valid_rate, Result};
use vx_reperform::reperform::{EvidenceStatus, FrameEvidence, Note, PerformanceSummary};

pub mod acoustic_math;
pub mod acoustics_physics;
pub mod book_priors;
#[cfg(feature = "multi-codec")]
pub mod codec_and_library_autodiscovery;
#[cfg(feature = "multi-codec")]
pub mod non_destructive_batch_mirror;
pub mod reference_profiles;
pub mod rosetta_204_dispersion_router;
pub mod rosetta_204_signature_bank;
pub mod shape_profile;
pub mod studio_catalog;

/// Acyclic read-only view over extracted single-source performance cues so
/// `reference_profiles` and `shape_profile` operate identically on `Performance`
/// without creating a reverse dependency on `vectracraft-mono`.
pub trait PerformanceCuesView: Serialize {
    fn rate(&self) -> u32;
    fn samples(&self) -> usize;
    fn hop_s(&self) -> f64;
    fn notes(&self) -> &[Note];
    fn frame_evidence(&self) -> &[FrameEvidence];

    fn summary(&self) -> PerformanceSummary {
        let mut supported = 0;
        let mut uncertain = 0;
        let mut out_of_target = 0;
        let mut silence = 0;
        for f in self.frame_evidence() {
            match f.status {
                EvidenceStatus::Supported => supported += 1,
                EvidenceStatus::Uncertain => uncertain += 1,
                EvidenceStatus::OutOfTarget => out_of_target += 1,
                EvidenceStatus::Silence => silence += 1,
            }
        }
        let total_repicks = self
            .notes()
            .iter()
            .filter_map(|n| n.re_picks.as_ref())
            .map(Vec::len)
            .sum();
        let raw_hop_s = self.hop_s();
        let hop_s = if raw_hop_s.is_finite() && raw_hop_s > 0.0 {
            raw_hop_s.clamp(1.0e-4, 1.0)
        } else {
            0.005
        };
        let overlapping_ring_notes = self
            .notes()
            .windows(2)
            .filter(|pair| {
                pair[0].end.is_finite()
                    && pair[1].start.is_finite()
                    && pair[0].end > pair[1].start + hop_s * 1.5
            })
            .count();
        let rate = self.rate().clamp(8_000, 384_000);
        let samples = self.samples();
        PerformanceSummary {
            rate,
            samples,
            duration_s: samples as f64 / f64::from(rate),
            hop_s,
            note_count: self.notes().len(),
            total_repicks,
            overlapping_ring_notes,
            supported_frames: supported,
            uncertain_frames: uncertain,
            out_of_target_frames: out_of_target,
            silence_frames: silence,
        }
    }
}

/// Standalone serializable cue container implementing [`PerformanceCuesView`] for
/// headless `vx-instruments` unit tests and external callers.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SimplePerformanceCues {
    pub rate: u32,
    pub samples: usize,
    pub hop_s: f64,
    pub notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frame_evidence: Vec<FrameEvidence>,
}

impl PerformanceCuesView for SimplePerformanceCues {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn samples(&self) -> usize {
        self.samples
    }

    fn hop_s(&self) -> f64 {
        self.hop_s
    }

    fn notes(&self) -> &[Note] {
        &self.notes
    }

    fn frame_evidence(&self) -> &[FrameEvidence] {
        &self.frame_evidence
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_reperform::reperform::Shape;

    #[test]
    fn performance_cues_summary_sanitizes_non_finite_hop_extreme_rates_and_corrupt_note_bounds() {
        let poisoned = SimplePerformanceCues {
            rate: 0,
            samples: 48_000,
            hop_s: f64::NAN,
            notes: vec![
                Note {
                    string_id: None,
                    re_picks: None,
                    start: f64::NAN,
                    end: f64::INFINITY,
                    hz: vec![440.0],
                    level_steps: vec![0.2],
                    _accent: None,
                    shape: Shape::default(),
                },
                Note {
                    string_id: None,
                    re_picks: None,
                    start: 0.0,
                    end: f64::NAN,
                    hz: vec![440.0],
                    level_steps: vec![0.2],
                    _accent: None,
                    shape: Shape::default(),
                },
            ],
            frame_evidence: vec![],
        };
        let summary = poisoned.summary();
        assert_eq!(summary.rate, 8_000);
        assert!(summary.hop_s.is_finite() && (summary.hop_s - 0.005).abs() < 1e-12);
        assert!(summary.duration_s.is_finite() && summary.duration_s > 0.0);
        assert_eq!(summary.overlapping_ring_notes, 0);

        let high_rate = SimplePerformanceCues {
            rate: u32::MAX,
            samples: 384_000,
            hop_s: f64::INFINITY,
            notes: vec![],
            frame_evidence: vec![],
        };
        let hi_summary = high_rate.summary();
        assert_eq!(hi_summary.rate, 384_000);
        assert!((hi_summary.duration_s - 1.0).abs() < 1e-12);
        assert!(hi_summary.hop_s.is_finite());
    }
}
