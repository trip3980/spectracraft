// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Offline instrument, microphone, and acoustic surface catalogs, peer-reviewed room
//! and body acoustic physics, studio calculators, loose reference profiles,
//! single-source reference shape extraction, Rosetta 204 signature bank, and
//! first-launch universal codec + sample-library auto-discovery for VectraCraft.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
pub use vc_core::{digest, dsp, valid_rate, Result};
use vc_reperform::reperform::{EvidenceStatus, FrameEvidence, Note, PerformanceSummary};

pub mod acoustic_math;
pub mod acoustics_physics;
pub mod book_priors;
#[cfg(feature = "multi-codec")]
pub mod codec_and_library_autodiscovery;
#[cfg(feature = "multi-codec")]
pub mod non_destructive_batch_mirror;
pub mod reference_profiles;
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
        let hop_s = self.hop_s();
        let overlapping_ring_notes = self
            .notes()
            .windows(2)
            .filter(|pair| pair[0].end > pair[1].start + hop_s * 1.5)
            .count();
        let rate = self.rate();
        let samples = self.samples();
        PerformanceSummary {
            rate,
            samples,
            duration_s: samples as f64 / f64::from(rate.max(1)),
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
/// headless `vc-instruments` unit tests and external callers.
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
