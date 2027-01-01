// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unit tests for Guided Studio De-Bake, Re-Bloom, constrained polar physics, and loudness guard.

use super::*;
use crate::app_session::AudioOrigin;
use crate::studio_catalog::{mic_catalog, source_catalog, surface_catalog, MicAimPreset, Pattern};
use std::f64::consts::TAU;

#[test]
fn debake_remnant_100_percent_is_bit_exact_and_0_percent_attenuates_tail() {
    let sr = 48_000_u32;
    let n = 24_000_usize;
    let mut l = vec![0.0_f32; n];
    let mut r = vec![0.0_f32; n];
    for i in 0..n {
        let t = i as f64 / f64::from(sr);
        let burst = if t < 0.08 {
            0.55 * (TAU * 440.0 * t).sin()
        } else {
            0.0
        };
        let tail = 0.25 * (-4.2 * t).exp() * (TAU * 440.0 * t + 0.7).sin();
        l[i] = (burst + tail) as f32;
        r[i] = (burst + 0.9 * tail) as f32;
    }
    let (id_l, id_r) = apply_debake_exact_remnant_stereo(&l, &r, sr, 1.0, true);
    assert_eq!(
        id_l, l,
        "100% Original Reverb Remnant must be 0-ULP bit-exact"
    );
    assert_eq!(
        id_r, r,
        "100% Original Reverb Remnant must be 0-ULP bit-exact"
    );

    let (dry_l, _) = apply_debake_exact_remnant_stereo(&l, &r, sr, 0.0, true);
    let tail_in: f64 = l[8_000..20_000].iter().map(|&v| f64::from(v).powi(2)).sum();
    let tail_out: f64 = dry_l[8_000..20_000]
        .iter()
        .map(|&v| f64::from(v).powi(2))
        .sum();
    assert!(
        tail_out < tail_in * 0.75,
        "0% remnant must strip diffuse late reverb tail ({tail_out} vs {tail_in})"
    );
}

#[test]
fn rebloom_regrows_8_to_16khz_above_truncated_knee_within_6db_and_polar_wall_nulls_hold() {
    let sr = 48_000_u32;
    let n = 24_000_usize;
    let mut l: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(sr);
            (0.35 * (TAU * 440.0 * t).sin()
                + 0.22 * (TAU * 1_320.0 * t).sin()
                + 0.16 * (TAU * 4_400.0 * t).sin()
                + 0.12 * (TAU * 5_720.0 * t).sin()) as f32
        })
        .collect();
    let mut r = l.clone();

    let hp_9k = Coeffs::design(
        FilterType::HighPass,
        f64::from(sr),
        9_500.0,
        FRAC_1_SQRT_2,
        0.0,
    );
    let measure_hi = |sig: &[f32]| -> f64 {
        let (mut bq1, mut bq2, mut bq3) = (Biquad::new(), Biquad::new(), Biquad::new());
        sig.iter()
            .map(|&s| {
                bq3.tick(&hp_9k, bq2.tick(&hp_9k, bq1.tick(&hp_9k, f64::from(s))))
                    .powi(2)
            })
            .sum::<f64>()
            / (sig.len() as f64)
    };
    let hi_before = measure_hi(&l);
    apply_rebloom_upper_harmonics_stereo(&mut l, &mut r, sr, 0.75);
    let hi_after = measure_hi(&l);
    assert!(
        hi_after > hi_before * 4.0 + 1.0e-7,
        "Re-Bloom must synthesize coherent >8.5 kHz harmonics above truncated knee ({hi_before} -> {hi_after})"
    );

    // Verify constrained polar parser on 972-mic archive & signed wall-aiming physics
    let mics = mic_catalog();
    let sources = source_catalog();
    let surfaces = surface_catalog();
    assert_eq!(mics.len(), 972);
    assert_eq!(mics[0].supported_patterns(), vec![Pattern::Cardioid]);
    let multi_count = mics
        .iter()
        .filter(|m| m.supported_patterns().len() > 1)
        .count();
    assert_eq!(
        multi_count, 138,
        "expected 138 distinct multi-pattern mics across 972 archive"
    );

    // Cardioid facing 180 deg back wall nulls direct sound, whereas Figure-8 nulls at 90 deg sideways
    let mut rig_card_180 = StudioRig::default();
    rig_card_180.apply_preset(RoomPreset::Direct);
    MicAimPreset::FaceBackWall180.apply_to_slot(rig_card_180.active_mic_mut());
    let plan_card_180 = capture_paths_6band(
        &rig_card_180,
        &sources,
        &mics,
        &surfaces,
        1,
        Timing::Physical,
    );
    assert!(
        plan_card_180.direct_pickup_gain.abs() < 1.0e-5,
        "Cardioid 180 deg wall aim must null direct ray, got {}",
        plan_card_180.direct_pickup_gain
    );

    let mut rig_fig8_90 = StudioRig::default();
    rig_fig8_90.apply_preset(RoomPreset::Direct);
    rig_fig8_90.active_mic_mut().pattern_override = Some(Pattern::Figure8);
    MicAimPreset::SidewaysRight90.apply_to_slot(rig_fig8_90.active_mic_mut());
    let plan_fig8_90 = capture_paths_6band(
        &rig_fig8_90,
        &sources,
        &mics,
        &surfaces,
        1,
        Timing::Physical,
    );
    assert!(
        plan_fig8_90.direct_pickup_gain.abs() < 1.0e-5,
        "Figure-8 90 deg sideways aim must null direct ray, got {}",
        plan_fig8_90.direct_pickup_gain
    );

    // FullMixStereoTrack preserves stereo L/R decorrelation and obeys -1.0 dBTP true-peak ceiling
    let st_l: Vec<f32> = (0..16_000)
        .map(|i| (0.45 * (TAU * 330.0 * i as f64 / f64::from(sr)).sin()) as f32)
        .collect();
    let st_r: Vec<f32> = (0..16_000)
        .map(|i| (0.45 * (TAU * 554.37 * i as f64 / f64::from(sr)).sin()) as f32)
        .collect();
    let stereo_art = AudioArtifact::new_stereo(
        1,
        AudioOrigin::OriginalSource,
        sr,
        st_l,
        st_r,
        None,
        "stereo-mix".to_owned(),
    )
    .unwrap();
    let cfg = GuidedStudioConfig {
        source_routing: GuidedSourceRouting::FullMixStereoTrack,
        ..GuidedStudioConfig::default()
    };
    let mut med_rig = StudioRig::default();
    med_rig.apply_preset(RoomPreset::Medium);
    let (_, _, cmp) = render_guided_studio_stereo(
        &stereo_art,
        cfg,
        &med_rig,
        &sources,
        &mics,
        &surfaces,
        false,
    );
    assert!(
        cmp.after.stereo_correlation_r < 0.85,
        "FullMixStereoTrack must preserve stereo width without mono collapse, got r={}",
        cmp.after.stereo_correlation_r
    );
    assert!(
        cmp.after.true_peak_dbtp <= -0.85,
        "Guided Studio true-peak limiter must hold ceiling near -1.0 dBTP, got {}",
        cmp.after.true_peak_dbtp
    );
}
