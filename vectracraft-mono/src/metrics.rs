// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Thin facade delegating pure audio measurement metrics & loudness to `vc-qa`.

pub use vc_qa::metrics::*;

use crate::Result;

/// Evaluate frozen portion-level criteria for a harmonic `Packet` against candidate audio `y`.
pub fn criteria(
    x: &[f32],
    y: &[f32],
    packet: &crate::harmonic::Packet,
) -> Result<serde_json::Value> {
    packet.validate()?;
    if x.len() != y.len() || x.len() != packet.samples || packet.voiced.is_empty() {
        return Err("Criteria length mismatch".into());
    }
    let rate = packet.rate;
    let fitted = crate::harmonic::analyze(y, rate, packet.profile)?;
    vc_qa::metrics::criteria_from_pitch_tracks(
        x,
        y,
        rate,
        packet.samples,
        &packet.pitch,
        &packet.voiced,
        &fitted.pitch,
        &fitted.voiced,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reexported_metrics_facade_scores_known_tone_and_loudness_if_enabled() {
        let rate = 48_000_u32;
        let x: Vec<f32> = (0..rate as usize)
            .map(|i| {
                if i < 4_800 {
                    0.0
                } else {
                    (0.2 * (-((i - 4_800) as f64) / 18_000.0).exp()
                        * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(rate)).sin())
                        as f32
                }
            })
            .collect();
        assert!(frozen_score(&x, &x, rate, true).unwrap().failed.is_empty());
        let report =
            compute_artifact_measurement(1, "facade-test".to_string(), &x, 1, rate).unwrap();
        assert!(report.sample_peak_dbfs.is_some());
        #[cfg(feature = "loudness")]
        assert!(report.loudness.integrated_lufs.is_some());
    }
}
