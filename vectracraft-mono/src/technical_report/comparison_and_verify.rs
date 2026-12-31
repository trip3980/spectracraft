// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Post-blind solo-instrument signature verification and comparison summary spoke.
use super::*;

/// Strictly post-blind solo-instrument signature verification gate.
/// Runs ONLY after both `BeforeReport` and `AfterReport` exist independently.
/// Fails if foreign instrument signatures, residual archive artifacts, mismatched SM7/padded-room
/// signatures, or harmonic register inconsistencies remain.
pub fn verify_solo_instrument_signatures(
    before: &BeforeReport,
    after: &AfterReport,
    conditions: &CaptureConditionsSpec,
) -> SignatureVerificationReport {
    let mut checks = Vec::new();

    // 1. No foreign instrument signatures & instrument family consistency
    let family_matches = before.signatures.instrument.inferred_family
        == after.signatures.instrument.inferred_family
        && after.signatures.instrument.inferred_family != "unknown_or_mixed";
    let no_foreign_flags = after
        .signatures
        .instrument
        .detected_foreign_signatures
        .is_empty();
    let no_foreign_instrument_signatures = family_matches && no_foreign_flags;
    checks.push(SignatureCheckItem {
        id: "no_foreign_instrument_signatures".into(),
        label: "Instrument identity preserved & zero foreign signatures".into(),
        passed: no_foreign_instrument_signatures,
        detail: format!(
            "Before=`{}` ({:.0}%) -> After=`{}` ({:.0}%); foreign_flags={}",
            before.signatures.instrument.inferred_family,
            before.signatures.instrument.confidence * 100.0,
            after.signatures.instrument.inferred_family,
            after.signatures.instrument.confidence * 100.0,
            if no_foreign_flags {
                "none".to_string()
            } else {
                after
                    .signatures
                    .instrument
                    .detected_foreign_signatures
                    .join("; ")
            }
        ),
    });

    // 2. Original archive room, mic, or noise signatures absent in final output
    let snr_improved = after.estimated_snr_db >= (before.estimated_snr_db + 6.0).min(35.0)
        && after.estimated_snr_db >= 28.0;
    let noise_reduced = after.residual_noise_dbfs <= before.noise_floor_dbfs - 6.0
        || after.residual_noise_dbfs <= -72.0;
    let defects_absent = !after.dc_present
        && !after.clipping_present
        && after.detected_mains_hum_hz.is_none()
        && after.click_count == 0
        && after.dropout_count == 0;
    let stationary_floor_clean = after.stationary_noise_ratio <= 0.01;
    let archive_hiss_absent = after.upper_band_phase_coherence >= 0.20;
    let original_archive_signatures_absent = snr_improved
        && noise_reduced
        && defects_absent
        && stationary_floor_clean
        && archive_hiss_absent;
    checks.push(SignatureCheckItem {
        id: "original_archive_signatures_absent".into(),
        label: "Original archive noise, crackle, hum & vintage mic/room signatures absent".into(),
        passed: original_archive_signatures_absent,
        detail: format!(
            "Noise floor {:.1} -> {:.1} dBFS · SNR {:.1} -> {:.1} dB · Clicks {} -> {} · Dropouts {} -> {} · Stationary {:.1}% -> {:.2}% · Upper coherence {:.2} -> {:.2}",
            before.noise_floor_dbfs,
            after.residual_noise_dbfs,
            before.estimated_snr_db,
            after.estimated_snr_db,
            before.click_count,
            after.click_count,
            before.dropout_count,
            after.dropout_count,
            before.stationary_noise_ratio * 100.0,
            after.stationary_noise_ratio * 100.0,
            before.upper_band_phase_coherence,
            after.upper_band_phase_coherence
        ),
    });

    // 3. Applied Shure SM7 & 10×10×10 ft padded room signatures match stated conditions
    let expects_sm7 = conditions.mic_model.to_lowercase().contains("sm7");
    let expects_padded = conditions.room_material.to_lowercase().contains("padded")
        || conditions.room_material.to_lowercase().contains("foam");
    let mic_ok = if expects_sm7 {
        after.signatures.mic.matches_sm7_class
    } else {
        true
    };
    let room_ok = if expects_padded {
        after.signatures.room.hf_damping_ratio_db >= 12.0
            && after.signatures.room.estimated_rt60_s.unwrap_or(0.15) <= 0.30
            && after
                .signatures
                .room
                .inferred_material_class
                .to_lowercase()
                .contains("padded")
    } else {
        true
    };
    let spatial_ok = if !conditions.mic_distance_ft.is_finite() || conditions.mic_distance_ft <= 0.0
    {
        false
    } else if conditions.mic_distance_ft <= 3.0 {
        after.signatures.spatial.direct_to_reverberant_ratio_db >= 8.0
            && after
                .signatures
                .spatial
                .estimated_mic_distance_ft
                .map(|d| d <= 3.5)
                .unwrap_or(false)
    } else {
        true
    };
    let applied_sm7_and_padded_room_match = mic_ok && room_ok && spatial_ok;
    checks.push(SignatureCheckItem {
        id: "applied_sm7_and_padded_room_match".into(),
        label: format!(
            "Applied {} (@ {:.0} ft) & {:.0}×{:.0}×{:.0} ft {} room signatures match",
            conditions.mic_model,
            conditions.mic_distance_ft,
            conditions.room_dimensions_ft[0],
            conditions.room_dimensions_ft[1],
            conditions.room_dimensions_ft[2],
            conditions.room_material
        ),
        passed: applied_sm7_and_padded_room_match,
        detail: format!(
            "SM7 match={} (score {:.2}, sub-55 {:+.1} dB, >10k {:+.1} dB) · Room=`{}` (HF damp {:.1} dB, eff RT60 {:.2} s) · Spatial DRR {:.1} dB (est dist ~{:.1} ft)",
            after.signatures.mic.matches_sm7_class,
            after.signatures.mic.sm7_signature_score,
            after.signatures.mic.sub_55hz_rolloff_db,
            after.signatures.mic.hf_rolloff_above_10khz_db,
            after.signatures.room.inferred_material_class,
            after.signatures.room.hf_damping_ratio_db,
            after.signatures.room.estimated_rt60_s.unwrap_or(0.0),
            after.signatures.spatial.direct_to_reverberant_ratio_db,
            after.signatures.spatial.estimated_mic_distance_ft.unwrap_or(0.0)
        ),
    });

    // 4. Harmonic content consistent with identified solo instrument
    let f0_ratio = if before.signatures.harmonic.median_f0_hz > 20.0
        && after.signatures.harmonic.median_f0_hz > 20.0
    {
        let a = after.signatures.harmonic.median_f0_hz;
        let b = before.signatures.harmonic.median_f0_hz;
        (a / b).max(b / a)
    } else {
        99.0
    };
    let f0_register_consistent =
        f0_ratio <= 1.65 && (70.0..=1_450.0).contains(&after.signatures.harmonic.median_f0_hz);
    let hnr_strong = after.signatures.harmonic.harmonic_to_noise_ratio_db >= 6.0;
    let odd_even_balanced = after.signatures.harmonic.odd_even_harmonic_ratio_db.abs() <= 10.0;
    let harmonic_content_consistent = f0_register_consistent && hnr_strong && odd_even_balanced;
    checks.push(SignatureCheckItem {
        id: "harmonic_content_consistent".into(),
        label: "Harmonic content & pitch register consistent with input instrument".into(),
        passed: harmonic_content_consistent,
        detail: format!(
            "Median F0 {:.1} -> {:.1} Hz (ratio {:.2}×) · HNR {:.1} -> {:.1} dB · Odd/Even {:+.1} -> {:+.1} dB · Partials {:.1} -> {:.1}",
            before.signatures.harmonic.median_f0_hz,
            after.signatures.harmonic.median_f0_hz,
            f0_ratio,
            before.signatures.harmonic.harmonic_to_noise_ratio_db,
            after.signatures.harmonic.harmonic_to_noise_ratio_db,
            before.signatures.harmonic.odd_even_harmonic_ratio_db,
            after.signatures.harmonic.odd_even_harmonic_ratio_db,
            before.signatures.harmonic.harmonic_richness_partials,
            after.signatures.harmonic.harmonic_richness_partials
        ),
    });

    let all_passed = no_foreign_instrument_signatures
        && original_archive_signatures_absent
        && applied_sm7_and_padded_room_match
        && harmonic_content_consistent;

    SignatureVerificationReport {
        generated_after_both_blind_reports: true,
        expected_conditions: conditions.clone(),
        no_foreign_instrument_signatures,
        original_archive_signatures_absent,
        applied_sm7_and_padded_room_match,
        harmonic_content_consistent,
        all_passed,
        checks,
    }
}

/// Comparison summary generated ONLY after both independent blind reports exist.
/// Emits only numeric deltas large enough to matter — zero narrative invention.
pub fn build_comparison_summary(before: &BeforeReport, after: &AfterReport) -> ComparisonSummary {
    let mut deltas = Vec::new();

    // 1. Mains hum 50/60 Hz energy delta
    let d50 = after.hum_50hz_db - before.hum_50hz_db;
    let d60 = after.hum_60hz_db - before.hum_60hz_db;
    if d50.abs() >= 3.0 && (before.hum_50hz_db > -80.0 || after.hum_50hz_db > -80.0) {
        deltas.push(DeltaItem {
            metric: "50 Hz energy".into(),
            summary: format!("50 Hz energy {d50:+.1} dB"),
            before_value: format!("{:.1} dBFS", before.hum_50hz_db),
            after_value: format!("{:.1} dBFS", after.hum_50hz_db),
            delta_numeric: Some(d50),
            unit: "dB".into(),
        });
    }
    if d60.abs() >= 3.0 && (before.hum_60hz_db > -80.0 || after.hum_60hz_db > -80.0) {
        deltas.push(DeltaItem {
            metric: "60 Hz energy".into(),
            summary: format!("60 Hz energy {d60:+.1} dB"),
            before_value: format!("{:.1} dBFS", before.hum_60hz_db),
            after_value: format!("{:.1} dBFS", after.hum_60hz_db),
            delta_numeric: Some(d60),
            unit: "dB".into(),
        });
    }

    // 2. Noise floor / residual noise delta
    let d_noise = after.residual_noise_dbfs - before.noise_floor_dbfs;
    if d_noise.abs() >= 1.5 {
        deltas.push(DeltaItem {
            metric: "Noise floor".into(),
            summary: format!("Noise floor {d_noise:+.1} dB"),
            before_value: format!("{:.1} dBFS", before.noise_floor_dbfs),
            after_value: format!("{:.1} dBFS", after.residual_noise_dbfs),
            delta_numeric: Some(d_noise),
            unit: "dB".into(),
        });
    }

    // 3. DC offset removal or introduction
    if before.dc_present && !after.dc_present {
        deltas.push(DeltaItem {
            metric: "DC offset".into(),
            summary: format!(
                "DC removed ({:+.4} -> {:+.5})",
                before.dc_offset, after.dc_offset
            ),
            before_value: format!("{:+.5}", before.dc_offset),
            after_value: format!("{:+.5}", after.dc_offset),
            delta_numeric: Some(after.dc_offset.abs() - before.dc_offset.abs()),
            unit: "linear".into(),
        });
    } else if !before.dc_present && after.dc_present {
        deltas.push(DeltaItem {
            metric: "DC offset".into(),
            summary: format!("DC introduced ({:+.5})", after.dc_offset),
            before_value: format!("{:+.5}", before.dc_offset),
            after_value: format!("{:+.5}", after.dc_offset),
            delta_numeric: Some(after.dc_offset.abs() - before.dc_offset.abs()),
            unit: "linear".into(),
        });
    }

    // 4. Clipping cleared / introduced
    if before.clipping_present && !after.clipping_present {
        deltas.push(DeltaItem {
            metric: "Clipping".into(),
            summary: format!("Clipping cleared ({} -> 0 samples)", before.clipped_samples),
            before_value: format!("{} samples", before.clipped_samples),
            after_value: "0 samples".into(),
            delta_numeric: Some(-(before.clipped_samples as f64)),
            unit: "samples".into(),
        });
    } else if !before.clipping_present && after.clipping_present {
        deltas.push(DeltaItem {
            metric: "Clipping".into(),
            summary: format!("Clipping introduced ({} samples)", after.clipped_samples),
            before_value: "0 samples".into(),
            after_value: format!("{} samples", after.clipped_samples),
            delta_numeric: Some(after.clipped_samples as f64),
            unit: "samples".into(),
        });
    }

    // 5. Body resonance peaks at 100 Hz / 200 Hz (compare prominence delta AND relative band lift)
    let d_body_100 = after.body_100hz_prominence_db - before.body_100hz_prominence_db;
    let d_body_200 = after.body_200hz_prominence_db - before.body_200hz_prominence_db;
    let rel_100_lift = if before.third_octave_dbfs.len() > 16 && after.third_octave_dbfs.len() > 16
    {
        let mid_ref_shift = after.third_octave_dbfs[16] - before.third_octave_dbfs[16];
        (after.third_octave_dbfs[6] - before.third_octave_dbfs[6]) - mid_ref_shift
    } else {
        d_body_100
    };
    let rel_200_lift = if before.third_octave_dbfs.len() > 16 && after.third_octave_dbfs.len() > 16
    {
        let mid_ref_shift = after.third_octave_dbfs[16] - before.third_octave_dbfs[16];
        (after.third_octave_dbfs[9] - before.third_octave_dbfs[9]) - mid_ref_shift
    } else {
        d_body_200
    };

    let body_resonance_peaks_noted = after.body_resonance_visible
        || d_body_100 >= 0.75
        || d_body_200 >= 0.50
        || rel_100_lift >= 0.75
        || rel_200_lift >= 0.50;
    if body_resonance_peaks_noted {
        deltas.push(DeltaItem {
            metric: "Body resonance (100/200 Hz)".into(),
            summary: format!(
                "Body peaks at 100/200 Hz visible (100 Hz {:+.2} dB, 200 Hz {:+.2} dB prominence; delta {:+.2}/{:+.2} dB)",
                after.body_100hz_prominence_db,
                after.body_200hz_prominence_db,
                d_body_100,
                d_body_200
            ),
            before_value: format!(
                "{:+.2} / {:+.2} dB",
                before.body_100hz_prominence_db, before.body_200hz_prominence_db
            ),
            after_value: format!(
                "{:+.2} / {:+.2} dB",
                after.body_100hz_prominence_db, after.body_200hz_prominence_db
            ),
            delta_numeric: Some(d_body_100.max(d_body_200)),
            unit: "dB".into(),
        });
    }

    // 6. Loudness & True Peak deltas
    let d_lufs = after.integrated_lufs - before.integrated_lufs;
    if d_lufs.abs() >= 0.5 {
        deltas.push(DeltaItem {
            metric: "Integrated loudness".into(),
            summary: format!("Integrated loudness {d_lufs:+.2} LU"),
            before_value: format!("{:.2} LUFS", before.integrated_lufs),
            after_value: format!("{:.2} LUFS", after.integrated_lufs),
            delta_numeric: Some(d_lufs),
            unit: "LU".into(),
        });
    }
    let d_tp = after.true_peak_dbtp - before.true_peak_dbtp;
    if d_tp.abs() >= 0.5 {
        deltas.push(DeltaItem {
            metric: "True peak".into(),
            summary: format!("True peak {d_tp:+.2} dBTP"),
            before_value: format!("{:.2} dBTP", before.true_peak_dbtp),
            after_value: format!("{:.2} dBTP", after.true_peak_dbtp),
            delta_numeric: Some(d_tp),
            unit: "dBTP".into(),
        });
    }

    // 7. Spectral balance shifts (centroid & high-band air)
    let d_cent = after.spectral_balance.centroid_hz - before.spectral_balance.centroid_hz;
    if d_cent.abs() >= 80.0 {
        deltas.push(DeltaItem {
            metric: "Spectral centroid".into(),
            summary: format!("Spectral centroid {d_cent:+.0} Hz"),
            before_value: format!("{:.0} Hz", before.spectral_balance.centroid_hz),
            after_value: format!("{:.0} Hz", after.spectral_balance.centroid_hz),
            delta_numeric: Some(d_cent),
            unit: "Hz".into(),
        });
    }
    let d_air = after.spectral_balance.air_band_dbfs - before.spectral_balance.air_band_dbfs;
    if d_air.abs() >= 2.0 {
        deltas.push(DeltaItem {
            metric: "Air band (6–20 kHz)".into(),
            summary: format!("Air band energy {d_air:+.1} dB"),
            before_value: format!("{:.1} dBFS", before.spectral_balance.air_band_dbfs),
            after_value: format!("{:.1} dBFS", after.spectral_balance.air_band_dbfs),
            delta_numeric: Some(d_air),
            unit: "dB".into(),
        });
    }

    // 8. Room tail delta (when measurable)
    if let Some(rt_after) = after.room_tail_rt60_s {
        let rt_before = before.estimated_rt60_s.unwrap_or(0.0);
        let d_rt = rt_after - rt_before;
        if d_rt.abs() >= 0.08 {
            deltas.push(DeltaItem {
                metric: "Room tail RT60".into(),
                summary: format!("Estimated room tail {d_rt:+.2} s"),
                before_value: before
                    .estimated_rt60_s
                    .map(|v| format!("{v:.2} s"))
                    .unwrap_or_else(|| "dry".into()),
                after_value: format!("{rt_after:.2} s"),
                delta_numeric: Some(d_rt),
                unit: "s".into(),
            });
        }
    }

    // 9. Explicit dropout / click verification line
    let no_unexpected_dropouts_or_clicks = after.dropout_count == 0 && after.click_count == 0;
    deltas.push(DeltaItem {
        metric: "Continuity & transients".into(),
        summary: if no_unexpected_dropouts_or_clicks {
            "No unexpected dropouts or clicks (0 dropouts, 0 click transients in final output)"
                .to_string()
        } else {
            format!(
                "Continuity anomaly: {} dropout(s), {} click transient(s) in final output",
                after.dropout_count, after.click_count
            )
        },
        before_value: format!(
            "{} dropouts / {} clicks",
            before.dropout_count, before.click_count
        ),
        after_value: format!(
            "{} dropouts / {} clicks",
            after.dropout_count, after.click_count
        ),
        delta_numeric: Some(
            (after.dropout_count as f64 + after.click_count as f64)
                - (before.dropout_count as f64 + before.click_count as f64),
        ),
        unit: "events".into(),
    });

    ComparisonSummary {
        generated_after_both_blind_reports: true,
        deltas,
        body_resonance_peaks_noted,
        no_unexpected_dropouts_or_clicks,
        common_span_samples: Some(before.samples.min(after.samples)),
        span_mismatch_note: None,
    }
}

// ======================= REAL AUDIO-BUFFER VIEWER PLOTS =======================
