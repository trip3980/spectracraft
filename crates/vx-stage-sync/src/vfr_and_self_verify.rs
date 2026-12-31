// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Variable-Frame-Rate (`VFR`) `PTS` Table Mapper and deterministic end-to-end
//! `vx_stage_sync` self-verification suite across all 21 cinema, PAL, HFR, and TV refresh rates.

use crate::{
    FLICKS_PER_SECOND, FrameRateSpec, LtcBiphaseDecoder, LtcBiphaseEncoder, SmpteTimecode,
    SyncError, TimelineSpeedStrategy, TvRefreshCadence, negotiate_display_sync,
};

/// Variable-Frame-Rate (`VFR`) & Dynamic HFR (`24 <-> 48 <-> 60 <-> 120 <-> 240 fps`) PTS Table Mapper.
pub struct VfrPtsTimeline {
    pts_flicks: Vec<u64>,
}

impl VfrPtsTimeline {
    pub fn from_pts_flicks(pts_flicks: Vec<u64>) -> Result<Self, SyncError> {
        if pts_flicks.is_empty() {
            return Err(SyncError::EmptyPtsTable);
        }
        for i in 1..pts_flicks.len() {
            if pts_flicks[i] < pts_flicks[i - 1] {
                return Err(SyncError::NonMonotonicPts {
                    index: i,
                    prev_flicks: pts_flicks[i - 1],
                    next_flicks: pts_flicks[i],
                });
            }
        }
        Ok(Self { pts_flicks })
    }

    /// Binary-searches the active video frame index and instantaneous frame rate at any `Flicks` timestamp.
    pub fn frame_at_flicks(&self, query_flicks: u64) -> (usize, f64) {
        let idx = match self.pts_flicks.binary_search(&query_flicks) {
            Ok(exact) => exact,
            Err(ins) => ins.saturating_sub(1),
        };
        let clamped_idx = idx.min(self.pts_flicks.len().saturating_sub(1));
        let inst_fps = if clamped_idx + 1 < self.pts_flicks.len() {
            let dt = self.pts_flicks[clamped_idx + 1].saturating_sub(self.pts_flicks[clamped_idx]);
            if dt > 0 {
                (FLICKS_PER_SECOND as f64) / (dt as f64)
            } else {
                0.0
            }
        } else if clamped_idx > 0 {
            let dt = self.pts_flicks[clamped_idx].saturating_sub(self.pts_flicks[clamped_idx - 1]);
            if dt > 0 {
                (FLICKS_PER_SECOND as f64) / (dt as f64)
            } else {
                0.0
            }
        } else {
            24.0
        };
        (clamped_idx, inst_fps)
    }
}

/// Runs the end-to-end deterministic self-verification suite across all 21 frame and refresh rates
/// without panicking (returns typed `SyncError::SelfVerificationInvariant` on any failure).
pub fn run_sync_self_verification() -> Result<(), SyncError> {
    for &rate in FrameRateSpec::ALL_KNOWN {
        let num_128 = (FLICKS_PER_SECOND as u128) * (rate.den as u128);
        if !(num_128).is_multiple_of(rate.num as u128) {
            return Err(SyncError::SelfVerificationInvariant(
                "non-zero Flicks remainder on known frame rate",
            ));
        }
    }

    let test_rates = [
        FrameRateSpec::FILM_23_976,
        FrameRateSpec::DCI_24,
        FrameRateSpec::PAL_25,
        FrameRateSpec::NTSC_29_97_DF,
        FrameRateSpec::BROADCAST_30,
        FrameRateSpec::PAL_HFR_50,
        FrameRateSpec::HFR_60,
        FrameRateSpec::TV_HFR_120,
    ];
    for &rate in &test_rates {
        let fs = 96_000u32;
        let mut enc = LtcBiphaseEncoder::new(fs)?;
        let mut dec = LtcBiphaseDecoder::new(fs)?;
        let mut pcm = Vec::new();
        let start_frame = 108_000u64;
        for offset in 0..16 {
            let mut tc = SmpteTimecode::from_total_frames(start_frame + offset, rate)?;
            tc.user_payload_24 = 0x5A_C3_1F;
            enc.encode_frame(&tc, rate, &mut pcm)?;
        }
        let events = dec.push_samples(&pcm);
        if events.len() < 14 {
            return Err(SyncError::SelfVerificationInvariant(
                "fewer than 14 LTC frames decoded across 16-frame burst",
            ));
        }
        let last = &events[events.len() - 1];
        if last.detected_rate != Some(rate) {
            return Err(SyncError::SelfVerificationInvariant(
                "LTC automatic rate detector mismatch",
            ));
        }
        if last.timecode.user_payload_24 != 0x5A_C3_1F {
            return Err(SyncError::SelfVerificationInvariant(
                "24-bit production user payload mismatch",
            ));
        }
    }

    let two_hours = 7_200 * FLICKS_PER_SECOND;
    let plan_24_on_240 = negotiate_display_sync(
        two_hours,
        Some(172_800),
        FrameRateSpec::DCI_24,
        two_hours,
        Some(172_800),
        FrameRateSpec::TV_240,
        true,
        85,
        true,
    )?;
    if plan_24_on_240.cadence
        != (TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: 10,
        })
        || plan_24_on_240.speed_strategy != TimelineSpeedStrategy::KeepWallClockUnity
    {
        return Err(SyncError::SelfVerificationInvariant(
            "24p on 240Hz cadence negotiation mismatch",
        ));
    }

    let plan_48_on_240 = negotiate_display_sync(
        two_hours,
        Some(345_600),
        FrameRateSpec::DCI_HFR_48,
        two_hours,
        Some(345_600),
        FrameRateSpec::TV_240,
        false,
        0,
        false,
    )?;
    if plan_48_on_240.cadence
        != (TvRefreshCadence::ExactIntegerPulldown {
            repeats_per_frame: 5,
        })
    {
        return Err(SyncError::SelfVerificationInvariant(
            "48p on 240Hz cadence negotiation mismatch",
        ));
    }

    let plan_pal_on_240_vrr = negotiate_display_sync(
        two_hours,
        Some(180_000),
        FrameRateSpec::PAL_25,
        two_hours,
        Some(180_000),
        FrameRateSpec::TV_240,
        true,
        40,
        false,
    )?;
    if plan_pal_on_240_vrr.cadence
        != (TvRefreshCadence::RecommendQmsVrrTarget {
            optimal_vrr_hz: FrameRateSpec::PAL_VRR_200,
        })
    {
        return Err(SyncError::SelfVerificationInvariant(
            "PAL 25p on 240Hz QMS-VRR negotiation mismatch",
        ));
    }

    Ok(())
}
