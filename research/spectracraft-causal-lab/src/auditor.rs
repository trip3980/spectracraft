//! Milestone M2 — Cross-Mode Physical Consistency Auditor (`02` §4.4, §8.4).
//!
//! Resolves Study 3's repetition blind spot (`42 -> 0` repeated artificial defects)
//! while preserving `0` false alarms on `3 Hz` / `4 Hz` intentional musical pulsation
//! and naturally fading clean harmonic tails.
//!
//! Track B isolated research module. Zero `.unwrap()` / `.expect()`.

/// Summary features extracted from a harmonic log-amplitude matrix `[mode][frame]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuditorFeatures {
    pub floor_gate_open: bool,
    pub max_edge_z: f64,
    pub sync_edge_rate: f64,
    pub rank2_smooth_r2: f64,
    pub passive_slope_violation_db_s: f64,
    /// Peak isolated negative-dip z-score occurring on a single harmonic (vs smooth beating).
    pub max_single_neg_dip_z: f64,
    /// Fraction of frames on the worst single harmonic that exceed the sharp edge threshold.
    pub max_single_mode_edge_rate: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditorVerdict {
    CleanOrFading,
    IntentionalPulsation,
    SingleHarmonicLocalizedDefect,
    SingleArtificialDefect,
    RepeatedArtificialDefect,
}

/// Compute robust median of a non-empty slice into a caller-provided scratch buffer.
pub fn median_inplace(buf: &mut [f64]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut finite_count = 0usize;
    for i in 0..buf.len() {
        if buf[i].is_finite() {
            buf.swap(finite_count, i);
            finite_count += 1;
        }
    }
    if finite_count == 0 {
        return 0.0;
    }
    let slice = &mut buf[..finite_count];
    slice.sort_by(f64::total_cmp);
    let mid = slice.len() / 2;
    if slice.len() % 2 == 1 {
        slice[mid]
    } else {
        0.5 * (slice[mid - 1] + slice[mid])
    }
}

/// Compute second-difference curvature energy and synchronous cross-harmonic edge rate
/// across `harmonics_db` (flattened row-major `n_modes * n_frames`).
///
/// A frame is flagged as a synchronous edge when at least `max(2, ceil(0.5 * n_modes))`
/// harmonics simultaneously exhibit `|d2(L_m)| / MAD > edge_z_thresh`.
pub fn extract_auditor_features(
    harmonics_db: &[f64],
    n_modes: usize,
    n_frames: usize,
    floor_db: f64,
    edge_z_thresh: f64,
) -> AuditorFeatures {
    let Some(total) = n_modes.checked_mul(n_frames) else {
        return AuditorFeatures {
            floor_gate_open: false,
            max_edge_z: 0.0,
            sync_edge_rate: 0.0,
            rank2_smooth_r2: 1.0,
            passive_slope_violation_db_s: 0.0,
            max_single_neg_dip_z: 0.0,
            max_single_mode_edge_rate: 0.0,
        };
    };
    if n_modes == 0 || n_frames < 5 || harmonics_db.len() < total {
        return AuditorFeatures {
            floor_gate_open: false,
            max_edge_z: 0.0,
            sync_edge_rate: 0.0,
            rank2_smooth_r2: 1.0,
            passive_slope_violation_db_s: 0.0,
            max_single_neg_dip_z: 0.0,
            max_single_mode_edge_rate: 0.0,
        };
    }

    // Floor gate: require mean finite energy across harmonics to stay above `floor_db`.
    let mut active_sum = 0.0;
    let mut active_count = 0usize;
    for &v in &harmonics_db[..total] {
        if v.is_finite() {
            active_sum += v;
            active_count += 1;
        }
    }
    let floor_gate_open = active_count > 0 && (active_sum / active_count as f64) > floor_db;

    let d2_len = n_frames - 2;
    let mut frame_hits = vec![0usize; d2_len];
    let mut max_edge_z = 0.0_f64;
    let mut scratch = vec![0.0_f64; d2_len];
    let mut max_pos_slope = 0.0_f64;
    let mut max_single_neg_dip_z = 0.0_f64;
    let mut max_single_mode_edge_rate = 0.0_f64;

    for m in 0..n_modes {
        let row = &harmonics_db[m * n_frames..(m + 1) * n_frames];
        for pair in row.windows(2) {
            if pair[0].is_finite() && pair[1].is_finite() {
                let slope = pair[1] - pair[0];
                if slope.is_finite() && slope > max_pos_slope {
                    max_pos_slope = slope;
                }
            }
        }
        for t in 0..d2_len {
            let (v0, v1, v2) = (row[t], row[t + 1], row[t + 2]);
            if !v0.is_finite() || !v1.is_finite() || !v2.is_finite() {
                scratch[t] = 0.0;
                continue;
            }
            let d2 = (v2 - 2.0 * v1 + v0).abs();
            scratch[t] = if d2.is_finite() { d2 } else { 0.0 };
        }
        let med = median_inplace(&mut scratch);
        let scale = (med * 1.4826).max(0.15);
        let mut mode_hits = 0usize;
        for t in 0..d2_len {
            let (v0, v1, v2) = (row[t], row[t + 1], row[t + 2]);
            if !v0.is_finite() || !v1.is_finite() || !v2.is_finite() {
                continue;
            }
            let signed_d2 = v2 - 2.0 * v1 + v0;
            if !signed_d2.is_finite() {
                continue;
            }
            let d2 = signed_d2.abs();
            let z = (d2 - med) / scale;
            if !z.is_finite() {
                continue;
            }
            if z > max_edge_z {
                max_edge_z = z;
            }
            if z > edge_z_thresh {
                frame_hits[t] += 1;
                mode_hits += 1;
                // A sharp unipolar notch/dropout creates a strong positive signed d2
                // (concavity upward at the bottom of the hole).
                if signed_d2 > 0.0 && z > max_single_neg_dip_z {
                    max_single_neg_dip_z = z;
                }
            }
        }
        let mode_rate = mode_hits as f64 / d2_len as f64;
        if mode_rate > max_single_mode_edge_rate {
            max_single_mode_edge_rate = mode_rate;
        }
    }

    let sync_quorum = if n_modes <= 2 {
        n_modes
    } else {
        n_modes.div_ceil(2).max(2)
    };
    let mut sync_frames = 0usize;
    for &h in &frame_hits {
        if h >= sync_quorum {
            sync_frames += 1;
        }
    }
    let sync_edge_rate = sync_frames as f64 / d2_len as f64;

    // Smoothness proxy for rank-2 beating: fraction of curvature energy outside sharp jumps.
    let mut sum_sq = 0.0;
    let mut spike_sq = 0.0;
    for m in 0..n_modes {
        let row = &harmonics_db[m * n_frames..(m + 1) * n_frames];
        for t in 0..d2_len {
            let d2 = row[t + 2] - 2.0 * row[t + 1] + row[t];
            let s = d2 * d2;
            if !s.is_finite() {
                continue;
            }
            sum_sq += s;
            if frame_hits[t] >= sync_quorum {
                spike_sq += s;
            }
        }
    }
    let rank2_smooth_r2 = if !sum_sq.is_finite() || sum_sq <= 1.0e-12 {
        1.0
    } else {
        (1.0 - spike_sq / sum_sq).clamp(0.0, 1.0)
    };

    AuditorFeatures {
        floor_gate_open,
        max_edge_z,
        sync_edge_rate,
        rank2_smooth_r2,
        passive_slope_violation_db_s: max_pos_slope,
        max_single_neg_dip_z,
        max_single_mode_edge_rate,
    }
}

/// Classify a harmonic region using both cross-harmonic synchronous edges and smoothness.
/// Repeated defects are distinguished from smooth 3–4 Hz pulsation because pulsation yields
/// `sync_edge_rate ~= 0`, `max_single_neg_dip_z < 10.0`, and high `rank2_smooth_r2`.
pub fn classify_auditor_features(
    f: AuditorFeatures,
    sync_edge_thresh: f64,
    single_edge_z_thresh: f64,
    pulsation_smooth_r2_thresh: f64,
) -> AuditorVerdict {
    if !f.floor_gate_open {
        return AuditorVerdict::CleanOrFading;
    }
    if f.sync_edge_rate >= sync_edge_thresh && f.max_edge_z >= single_edge_z_thresh {
        if f.sync_edge_rate >= 0.045 {
            return AuditorVerdict::RepeatedArtificialDefect;
        }
        return AuditorVerdict::SingleArtificialDefect;
    }
    // Single-harmonic sharp notch safeguard: requires extreme upward concavity spike
    // confined to a sparse fraction of frames (avoids triggering on smooth vibrato/beating).
    if f.max_single_neg_dip_z >= 10.0 && f.max_single_mode_edge_rate <= 0.12 {
        return AuditorVerdict::SingleHarmonicLocalizedDefect;
    }
    if f.sync_edge_rate < sync_edge_thresh && f.rank2_smooth_r2 >= pulsation_smooth_r2_thresh {
        return AuditorVerdict::IntentionalPulsation;
    }
    AuditorVerdict::CleanOrFading
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn distinguishes_smooth_pulsation_from_repeated_sync_and_single_harmonic_defects() {
        let n_modes = 4;
        let n_frames = 200;
        let dt = 0.005; // 1.0 s total

        let mut vibrato = vec![0.0; n_modes * n_frames];
        for m in 0..n_modes {
            for t in 0..n_frames {
                let s = t as f64 * dt;
                let phase = 2.0 * PI * 3.5 * s + 0.1 * m as f64;
                vibrato[m * n_frames + t] = -2.0 * s + 3.0 * phase.sin();
            }
        }
        let fv = extract_auditor_features(&vibrato, n_modes, n_frames, -35.0, 5.0);
        assert_eq!(
            classify_auditor_features(fv, 0.01, 5.0, 0.90),
            AuditorVerdict::IntentionalPulsation
        );

        let mut repeated = vec![0.0; n_modes * n_frames];
        for m in 0..n_modes {
            for t in 0..n_frames {
                let s = t as f64 * dt;
                let glitch = if t % 35 == 10 || t % 35 == 11 {
                    -14.0
                } else {
                    0.0
                };
                repeated[m * n_frames + t] = -2.0 * s + glitch;
            }
        }
        let fr = extract_auditor_features(&repeated, n_modes, n_frames, -35.0, 5.0);
        assert_eq!(
            classify_auditor_features(fr, 0.01, 5.0, 0.90),
            AuditorVerdict::RepeatedArtificialDefect
        );

        let mut single_h = vec![0.0; n_modes * n_frames];
        for m in 0..n_modes {
            for t in 0..n_frames {
                let s = t as f64 * dt;
                let notch = if m == 1 && (80..84).contains(&t) {
                    -12.0
                } else {
                    0.0
                };
                single_h[m * n_frames + t] = -2.0 * s + notch;
            }
        }
        let fs = extract_auditor_features(&single_h, n_modes, n_frames, -35.0, 5.0);
        assert_eq!(
            classify_auditor_features(fs, 0.01, 5.0, 0.90),
            AuditorVerdict::SingleHarmonicLocalizedDefect
        );
    }

    #[test]
    fn extract_auditor_features_sanitizes_sparse_non_finite_samples() {
        let mut data = vec![-12.0_f64; 3 * 32];
        data[5] = f64::NAN;
        data[32 + 12] = f64::INFINITY;
        let feats = extract_auditor_features(&data, 3, 32, -35.0, 5.0);
        assert!(feats.max_edge_z.is_finite());
        assert!(feats.sync_edge_rate.is_finite());
        assert!(feats.rank2_smooth_r2.is_finite());
        assert!(feats.passive_slope_violation_db_s.is_finite());
        assert!(feats.max_single_neg_dip_z.is_finite());
        assert!(feats.max_single_mode_edge_rate.is_finite());
    }
}
