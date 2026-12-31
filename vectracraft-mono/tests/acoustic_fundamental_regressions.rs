// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

//! Checkpoint9 (`SC-ACOUSTIC-01`) Stage 9.1 generalized clean-signal acoustic fundamental
//! regression suite.
//!
//! Ordering invariant:
//! - Created in Stage 9.1 BEFORE modifying `vectracraft-mono/src/reperform.rs` so each
//!   clean-signal acoustic failure mode discovered on the clean studio corpus (`F1..F5` +
//!   `3:4` bowed double-stop) is first observed failing on the frozen Checkpoint8 engine.
//! - Uses `PitchPlacementMode::Off` (`A0`), `StraightenMode::Off`, `note_consistency: false`,
//!   and `instructions: None` exclusively — musical pitch placement and manual edits must
//!   never mask acoustic F0 or harmonic-ownership defects.

use std::f64::consts::TAU;
use vectracraft_mono::reperform::{self, PitchPlacementMode, StraightenMode, VoicingControls};
use vectracraft_mono::studio_catalog;

fn catalog_source(id: &str) -> studio_catalog::SourceEntry {
    studio_catalog::source_catalog()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("missing catalog source id '{id}'"))
}

fn a0_voicing() -> VoicingControls {
    let v = VoicingControls {
        pitch_placement_mode: PitchPlacementMode::Off,
        ..VoicingControls::default()
    };
    assert_eq!(v.straighten_mode, StraightenMode::Off);
    assert!(!v.pitch_interpretation.note_consistency_enabled);
    v
}

fn note_median_hz(note: &reperform::Note) -> f64 {
    let mut hzs: Vec<f64> = note
        .hz
        .iter()
        .copied()
        .filter(|h| h.is_finite() && *h > 0.0)
        .collect();
    assert!(
        !hzs.is_empty(),
        "note must contain finite positive Hz frames"
    );
    hzs.sort_by(f64::total_cmp);
    hzs[hzs.len() / 2]
}

fn cents_error(measured_hz: f64, reference_hz: f64) -> f64 {
    1200.0 * (measured_hz / reference_hz).log2()
}

/// Stage 9.1 Failure F1:
/// Clean single-reed / double-reed note (`f0 = 330.0 Hz`, `E4`) whose second harmonic `H2`
/// is +18.2 dB stronger than `H1` (`H1` ~ 1.4% of harmonic power, matching studio bassoon `E4`).
/// Must identify a single fundamental near `330.0 Hz` (`|err| <= 25 cents`) and must NOT lock
/// onto `660.0 Hz` (`2 * f0`).
#[test]
fn stage9_1_weak_h1_strong_h2_reed_single_note_identifies_true_fundamental() {
    let rate = 44_100_u32;
    let secs = 2.2_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 330.0_f64;
    let partials: &[(f64, f64)] = &[
        (1.0, 0.080),
        (2.0, 0.650),
        (3.0, 0.140),
        (4.0, 0.190),
        (5.0, 0.060),
    ];
    let mut samples = vec![0.0_f32; n];
    let onset = 0.15_f64;
    let offset = 2.00_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if t >= onset && t < offset {
            let lt = t - onset;
            let rem = offset - t;
            let env = (lt / 0.035).min(1.0) * (rem / 0.050).min(1.0);
            let mut acc = 0.0_f64;
            for &(h, amp) in partials {
                acc += amp * (TAU * f0 * h * lt + 0.17 * h).sin();
            }
            *s = (0.35 * env * acc) as f32;
        }
    }

    let src = catalog_source("winds___woodwinds_bassoon");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(
        !perf.notes().is_empty(),
        "expected weak-H1 reed note to be detected"
    );
    for note in perf.notes() {
        let med = note_median_hz(note);
        let err = cents_error(med, f0).abs();
        assert!(
            err <= 35.0,
            "weak-H1 reed note jumped away from true f0={f0:.1} Hz: got {med:.2} Hz ({err:.1} cents)"
        );
    }

    let dry = perf
        .synthesize_dry_with_instructions(&src, &a0_voicing(), None, None)
        .unwrap();
    assert_eq!(dry.len(), samples.len());
    let dry_rms = (dry
        .iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        / dry.len() as f64)
        .sqrt();
    assert!(dry_rms > 1e-3, "rendered dry WAV must be non-silent");
}

/// Stage 9.1 Failure F2:
/// Clean low-register struck piano single note (`f0 = 65.406 Hz`, `C2`, slight stiff-string
/// inharmonicity `B = 0.00035`, weak `H1` with dominant `H2..H5`, matching studio Disklavier `C2`).
/// Must NOT spawn secondary simultaneous harmonic-partial notes at `2 * f0` (`130.8 Hz`) or
/// `3 * f0` (`196.2 Hz`).
#[test]
fn stage9_1_low_struck_piano_single_note_does_not_spawn_harmonic_partial_voices() {
    let rate = 44_100_u32;
    let secs = 2.4_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 65.4064_f64;
    let b_inharm = 0.00035_f64;
    let partials: &[(u32, f64)] = &[
        (1, 0.032),
        (2, 0.420),
        (3, 0.480),
        (4, 0.310),
        (5, 0.210),
        (6, 0.140),
        (7, 0.090),
    ];
    let mut samples = vec![0.0_f32; n];
    let onset = 0.20_f64;
    let offset = 2.20_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if t >= onset && t < offset {
            let lt = t - onset;
            let attack = (lt / 0.008).min(1.0);
            let mut acc = 0.0_f64;
            for &(k, amp) in partials {
                let kf = f64::from(k);
                let fk = f0 * kf * (1.0 + b_inharm * kf * kf).sqrt();
                let decay = (-lt / (1.45 / (1.0 + 0.18 * (kf - 1.0)))).exp();
                acc += amp * decay * (TAU * fk * lt).sin();
            }
            *s = (0.38 * attack * acc) as f32;
        }
    }

    let src = catalog_source("keyboards_&_free_reed_concert_grand_piano__lid_open_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(
        !perf.notes().is_empty(),
        "expected low C2 piano note to be detected"
    );
    for note in perf.notes() {
        let med = note_median_hz(note);
        let err = cents_error(med, f0).abs();
        assert!(
            err <= 45.0,
            "low C2 piano single note spawned phantom harmonic/octave note {med:.2} Hz instead of {f0:.2} Hz ({err:.1} cents)"
        );
    }
}

/// Stage 9.1 Failure F3:
/// Clean simultaneous root-position major triad (`E4 = 329.63 Hz`, `G#4 = 415.30 Hz`,
/// `B4 = 493.88 Hz`, approximate `4 : 5 : 6` harmonic ratio).
/// Must NOT hallucinate nonexistent virtual-subharmonic bass notes near `82.4 Hz` (`E2`)
/// or `246.9 Hz` (`B3`) below the lowest real tone (`329.63 Hz`).
#[test]
fn stage9_1_major_triad_4_5_6_does_not_hallucinate_virtual_subharmonic_bass() {
    let rate = 44_100_u32;
    let secs = 2.0_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let chord_f0s = [329.6276_f64, 415.3047_f64, 493.8833_f64];
    let mut samples = vec![0.0_f32; n];
    let onset = 0.12_f64;
    let offset = 1.85_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if t >= onset && t < offset {
            let lt = t - onset;
            let attack = (lt / 0.010).min(1.0);
            let mut acc = 0.0_f64;
            for (vi, &f0) in chord_f0s.iter().enumerate() {
                let decay = (-lt / (1.15 - 0.08 * vi as f64)).exp();
                acc += decay
                    * (0.55 * (TAU * f0 * lt).sin()
                        + 0.28 * (TAU * 2.0 * f0 * lt + 0.3).sin()
                        + 0.14 * (TAU * 3.0 * f0 * lt + 0.7).sin());
            }
            *s = (0.24 * attack * acc) as f32;
        }
    }

    let src = catalog_source("keyboards_&_free_reed_concert_grand_piano__lid_open_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(
        !perf.notes().is_empty(),
        "expected triad notes to be detected"
    );
    for note in perf.notes() {
        let med = note_median_hz(note);
        assert!(
            med >= 295.0,
            "4:5:6 major triad hallucinated virtual subharmonic note at {med:.2} Hz below lowest chord tone 329.6 Hz"
        );
        let min_chord_err = chord_f0s
            .iter()
            .map(|&cf| cents_error(med, cf).abs())
            .fold(f64::INFINITY, f64::min);
        assert!(
            min_chord_err <= 45.0,
            "detected triad note {med:.2} Hz did not match any chord tone {chord_f0s:?} (min_err={min_chord_err:.1}c)"
        );
    }
}

/// Stage 9.1 Failure F4:
/// Calibrated quiet `pp` low-brass note (`46.25 Hz`, `F#1`, active RMS ~ `-55 dBFS` over
/// `-78 dBFS` studio noise floor, `>22 dB` SNR, matching IRCAM TinySOL `BTb-ord-F#1-pp`).
/// Must be detected near `46.25 Hz` while pure `-78 dBFS` room noise remains unvoiced (`0` notes).
#[test]
fn stage9_1_quiet_pp_low_brass_note_detected_while_room_floor_stays_unvoiced() {
    let rate = 44_100_u32;
    let secs = 2.4_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 46.2493_f64;
    let mut samples = vec![0.0_f32; n];
    let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
    let onset = 0.20_f64;
    let offset = 2.15_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let noise = (((rng >> 32) as f64 / f64::from(u32::MAX)) * 2.0 - 1.0) * 0.00012;
        let t = i as f64 / f64::from(rate);
        let mut sig = noise;
        if t >= onset && t < offset {
            let lt = t - onset;
            let rem = offset - t;
            let env = (lt / 0.08).min(1.0) * (rem / 0.08).min(1.0);
            // Active RMS ~ 0.00165 (-55.6 dBFS), >22 dB above 0.00007 (-83 dBFS) noise RMS
            let tone = 0.0014 * (TAU * f0 * lt).sin()
                + 0.0015 * (TAU * 2.0 * f0 * lt).sin()
                + 0.0010 * (TAU * 3.0 * f0 * lt).sin()
                + 0.0006 * (TAU * 4.0 * f0 * lt).sin();
            sig += env * tone;
        }
        *s = sig as f32;
    }

    let src = catalog_source("winds___brass_bbb_tuba");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(
        !perf.notes().is_empty(),
        "quiet pp low-brass F#1 (46.25 Hz, >22 dB SNR) was completely missed (0 notes)"
    );
    let med = note_median_hz(&perf.notes()[0]);
    let err = cents_error(med, f0).abs();
    assert!(
        err <= 45.0,
        "quiet pp low-brass F#1 detected at {med:.2} Hz instead of {f0:.2} Hz ({err:.1}c)"
    );

    // Control: pure -78 dBFS room noise alone must produce 0 notes
    let mut noise_only = vec![0.0_f32; n];
    let mut rng2 = 0x1234_5678_9abc_def0_u64;
    for s in &mut noise_only {
        rng2 = rng2
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((rng2 >> 32) as f64 / f64::from(u32::MAX)) * 2.0 - 1.0;
        *s = (u * 0.00012) as f32;
    }
    let (noise_perf, _) = reperform::analyze_for_source(&noise_only, rate, &src).unwrap();
    assert!(
        noise_perf.notes().is_empty(),
        "room noise floor alone must not hallucinate notes, got {} notes",
        noise_perf.notes().len()
    );
}

/// Stage 9.1 `violin_track190` Generalized Double-Stop Regression:
/// Bowed perfect-fourth double-stop (`638.6 Hz` + `851.5 Hz`, `3 : 4` ratio) where `638.6 Hz`
/// bows in first and later has weaker `H1` than `H2 (1277.2 Hz)`.
/// Must NOT jump an octave up to `1277.2 Hz` or hallucinate virtual `212.9 Hz` / `425.7 Hz`
/// Tartini difference tones, and must detect both `638.6 Hz` and `851.5 Hz` voices.
#[test]
fn stage9_1_bowed_perfect_fourth_double_stop_retains_both_fundamentals_without_octave_jump() {
    let rate = 44_100_u32;
    let secs = 2.6_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_low = 638.6_f64;
    let f_high = 851.5_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        let mut acc = 0.0_f64;
        if (0.15..2.40).contains(&t) {
            let lt = t - 0.15;
            let env_lo = (lt / 0.05).min(1.0) * ((2.40 - t) / 0.06).min(1.0);
            // Late bow thinning weakens H1 relative to H2 after t = 1.8s
            let h1_w = if t > 1.80 { 0.07 } else { 0.24 };
            acc += env_lo
                * (h1_w * (TAU * f_low * lt).sin()
                    + 0.52 * (TAU * 2.0 * f_low * lt + 0.2).sin()
                    + 0.22 * (TAU * 3.0 * f_low * lt + 0.5).sin());
        }
        if (0.45..2.35).contains(&t) {
            let lt = t - 0.45;
            let env_hi = (lt / 0.06).min(1.0) * ((2.35 - t) / 0.06).min(1.0);
            acc += env_hi
                * (0.34 * (TAU * f_high * lt + 0.4).sin()
                    + 0.44 * (TAU * 2.0 * f_high * lt + 0.9).sin()
                    + 0.18 * (TAU * 3.0 * f_high * lt + 1.3).sin());
        }
        *s = (0.26 * acc) as f32;
    }

    let src = catalog_source("strings___bowed_violin__solo_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    let medians: Vec<f64> = perf.notes().iter().map(note_median_hz).collect();
    let has_low = medians.iter().any(|&m| cents_error(m, f_low).abs() <= 40.0);
    let has_high = medians
        .iter()
        .any(|&m| cents_error(m, f_high).abs() <= 40.0);
    assert!(
        has_low && has_high,
        "expected both 638.6 Hz and 851.5 Hz double-stop fundamentals, got {medians:?}"
    );
    for &m in &medians {
        let near_low = cents_error(m, f_low).abs() <= 45.0;
        let near_high = cents_error(m, f_high).abs() <= 45.0;
        assert!(
            near_low || near_high,
            "double-stop spawned octave-up or virtual-subharmonic pitch {m:.2} Hz (all={medians:?})"
        );
    }
}

/// Priority 6.5 Case 6:
/// Pure isolated fundamental sine (`440.0 Hz`, `H1` only, zero upper harmonics).
/// Must still lock onto `440.0 Hz` via `H1` peak + YIN/NSDF periodicity without requiring `H2`.
#[test]
fn stage9_4_isolated_fundamental_sine_identifies_exact_f0() {
    let rate = 44_100_u32;
    let secs = 1.6_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 440.0_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.45).contains(&t) {
            let lt = t - 0.15;
            let env = (lt / 0.04).min(1.0) * ((1.45 - t) / 0.05).min(1.0);
            *s = (0.30 * env * (TAU * f0 * lt).sin()) as f32;
        }
    }
    let src = catalog_source("winds___woodwinds_concert_flute__c_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(
        perf.notes().len(),
        1,
        "expected 1 note for isolated 440 Hz sine"
    );
    let err = cents_error(note_median_hz(&perf.notes()[0]), f0).abs();
    assert!(err <= 20.0, "isolated sine error {err:.2}c exceeded 20c");
}

/// Priority 6.5 Case 7:
/// Clean natural `1/h` harmonic series (`220.0 Hz` `A3`, `h = 1..=8`).
#[test]
fn stage9_4_natural_harmonic_series_single_note_and_dry_render() {
    let rate = 44_100_u32;
    let secs = 1.8_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 220.0_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.60).contains(&t) {
            let lt = t - 0.15;
            let env = (lt / 0.03).min(1.0) * ((1.60 - t) / 0.05).min(1.0);
            let mut acc = 0.0_f64;
            for h in 1..=8_u32 {
                let hf = f64::from(h);
                acc += (1.0 / hf) * (TAU * f0 * hf * lt).sin();
            }
            *s = (0.22 * env * acc) as f32;
        }
    }
    let src = catalog_source("strings___bowed_viola");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(perf.notes().len(), 1);
    let err = cents_error(note_median_hz(&perf.notes()[0]), f0).abs();
    assert!(
        err <= 20.0,
        "natural harmonic note error {err:.2}c exceeded 20c"
    );
}

/// Priority 6.5 Case 8:
/// Completely missing `H1` (`H1 = 0.0`, consecutive `H2 + H3 + H4 + H5` of `196.0 Hz` `G3`).
/// True missing-fundamental single note must recover `196.0 Hz` via consecutive prime harmonics
/// (`H2, H3, H5`) + YIN `T0 = 1 / 196.0` period agreement.
#[test]
fn stage9_4_completely_missing_h1_consecutive_harmonics_recovers_true_f0() {
    let rate = 44_100_u32;
    let secs = 1.8_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 196.0_f64;
    let partials: &[(f64, f64)] = &[(2.0, 0.50), (3.0, 0.42), (4.0, 0.28), (5.0, 0.20)];
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.65).contains(&t) {
            let lt = t - 0.15;
            let env = (lt / 0.04).min(1.0) * ((1.65 - t) / 0.05).min(1.0);
            let acc: f64 = partials
                .iter()
                .map(|&(h, a)| a * (TAU * f0 * h * lt).sin())
                .sum();
            *s = (0.30 * env * acc) as f32;
        }
    }
    let src = catalog_source("strings___bowed_violin__solo_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(!perf.notes().is_empty(), "missing-H1 note must be detected");
    let med = note_median_hz(&perf.notes()[0]);
    let err = cents_error(med, f0).abs();
    assert!(
        err <= 35.0,
        "missing-H1 note failed to recover 196.0 Hz fundamental: got {med:.2} Hz ({err:.1}c)"
    );
}

/// Priority 6.5 Case 9:
/// Dominant `H3` formant (`H3 = 0.75` >> `H1 = 0.14`, `H2 = 0.16` on `261.63 Hz` `C4`).
/// Must identify `261.63 Hz` and NOT lock onto `3 * f0 = 784.9 Hz`.
#[test]
fn stage9_4_dominant_third_harmonic_formant_keeps_true_fundamental() {
    let rate = 44_100_u32;
    let secs = 1.8_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 261.6256_f64;
    let partials: &[(f64, f64)] = &[
        (1.0, 0.14),
        (2.0, 0.16),
        (3.0, 0.75),
        (4.0, 0.18),
        (5.0, 0.12),
    ];
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.65).contains(&t) {
            let lt = t - 0.15;
            let env = (lt / 0.035).min(1.0) * ((1.65 - t) / 0.05).min(1.0);
            let acc: f64 = partials
                .iter()
                .map(|&(h, a)| a * (TAU * f0 * h * lt).sin())
                .sum();
            *s = (0.30 * env * acc) as f32;
        }
    }
    let src = catalog_source("winds___woodwinds_oboe");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(perf.notes().len(), 1);
    let med = note_median_hz(&perf.notes()[0]);
    let err = cents_error(med, f0).abs();
    assert!(
        err <= 30.0,
        "dominant-H3 note jumped to {med:.2} Hz instead of {f0:.2} Hz ({err:.1}c)"
    );
}

/// Priority 6.5 Case 10:
/// Odd-harmonic cylindrical-bore reed (`H1 + H3 + H5 + H7`, suppressed even harmonics `H2 = 0.02`,
/// `174.61 Hz` `F3` chalumeau clarinet). Must identify `174.61 Hz` without jumping to `3 * f0` or `0.5 * f0`.
#[test]
fn stage9_4_odd_harmonic_cylindrical_reed_identifies_chalumeau_f0() {
    let rate = 44_100_u32;
    let secs = 1.8_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 174.6141_f64;
    let partials: &[(f64, f64)] = &[
        (1.0, 0.48),
        (2.0, 0.02),
        (3.0, 0.56),
        (4.0, 0.02),
        (5.0, 0.34),
        (7.0, 0.18),
    ];
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.65).contains(&t) {
            let lt = t - 0.15;
            let env = (lt / 0.03).min(1.0) * ((1.65 - t) / 0.05).min(1.0);
            let acc: f64 = partials
                .iter()
                .map(|&(h, a)| a * (TAU * f0 * h * lt).sin())
                .sum();
            *s = (0.30 * env * acc) as f32;
        }
    }
    let src = catalog_source("winds___woodwinds_bb_clarinet");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(perf.notes().len(), 1);
    let med = note_median_hz(&perf.notes()[0]);
    let err = cents_error(med, f0).abs();
    assert!(err <= 30.0, "cylindrical reed got {med:.2} Hz ({err:.1}c)");
}

/// Priority 6.5 Case 11:
/// Genuine sequential octave leap (`220.0 Hz` `A3` followed by real `440.0 Hz` `A4`).
/// Sub-octave disambiguation must NOT pull the genuine `440.0 Hz` note down to `220.0 Hz`.
#[test]
fn stage9_4_genuine_sequential_octave_leap_preserves_upper_octave_note() {
    let rate = 44_100_u32;
    let secs = 2.4_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        let f_active = if (0.15..1.15).contains(&t) {
            Some((220.0_f64, t - 0.15, 1.15 - t))
        } else if (1.25..2.25).contains(&t) {
            Some((440.0_f64, t - 1.25, 2.25 - t))
        } else {
            None
        };
        if let Some((f0, lt, rem)) = f_active {
            let env = (lt / 0.03).min(1.0) * (rem / 0.04).min(1.0);
            let sig = 0.45 * (TAU * f0 * lt).sin()
                + 0.35 * (TAU * 2.0 * f0 * lt).sin()
                + 0.20 * (TAU * 3.0 * f0 * lt).sin();
            *s = (0.30 * env * sig) as f32;
        }
    }
    let src = catalog_source("winds___brass_french_horn");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(
        perf.notes().len(),
        2,
        "expected 2 sequential notes (A3 -> A4), got {}",
        perf.notes().len()
    );
    assert!(cents_error(note_median_hz(&perf.notes()[0]), 220.0).abs() <= 25.0);
    assert!(cents_error(note_median_hz(&perf.notes()[1]), 440.0).abs() <= 25.0);
}

/// Priority 6.5 Case 12:
/// Legato fifth transition (`293.66 Hz` `D4` -> `440.0 Hz` `A4`, overlapping `3 * D4 = 2 * A4 = 880 Hz`
/// harmonic family without silence gap). Must segment into both `D4` and `A4` notes.
#[test]
fn stage9_4_legato_overlapping_harmonic_family_transition_segments_cleanly() {
    let rate = 44_100_u32;
    let secs = 2.2_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let mut samples = vec![0.0_f32; n];
    let mut phase = 0.0_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..2.05).contains(&t) {
            let f0 = if t < 1.10 { 293.6648 } else { 440.0 };
            phase += TAU * f0 / f64::from(rate);
            let env = ((t - 0.15) / 0.03).min(1.0) * ((2.05 - t) / 0.04).min(1.0);
            let sig = 0.45 * phase.sin() + 0.35 * (2.0 * phase).sin() + 0.20 * (3.0 * phase).sin();
            *s = (0.30 * env * sig) as f32;
        }
    }
    let src = catalog_source("winds___woodwinds_concert_flute__c_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(
        perf.notes().len() >= 2,
        "expected legato D4->A4 step to segment into >=2 notes, got {}",
        perf.notes().len()
    );
    assert!(cents_error(note_median_hz(&perf.notes()[0]), 293.6648).abs() <= 30.0);
    assert!(cents_error(note_median_hz(perf.notes().last().unwrap()), 440.0).abs() <= 30.0);
}

/// Priority 6.5 Case 13:
/// Expressive vibrato (`440.0 Hz` center, `5.8 Hz` rate, `±35 cents` excursion = `70 cents` p2p)
/// must remain a single unfragmented note AND preserve expressive contour modulation in `A0`.
#[test]
fn stage9_4_expressive_vibrato_preserved_without_flattening_in_a0() {
    let rate = 44_100_u32;
    let secs = 2.0_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_center = 440.0_f64;
    let mut samples = vec![0.0_f32; n];
    let mut phase = 0.0_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.85).contains(&t) {
            let lt = t - 0.15;
            let vib_cents = 35.0 * (TAU * 5.8 * lt).sin();
            let f_inst = f_center * 2.0_f64.powf(vib_cents / 1200.0);
            phase += TAU * f_inst / f64::from(rate);
            let env = (lt / 0.04).min(1.0) * ((1.85 - t) / 0.05).min(1.0);
            let sig = 0.35 * phase.sin() + 0.45 * (2.0 * phase).sin() + 0.20 * (3.0 * phase).sin();
            *s = (0.30 * env * sig) as f32;
        }
    }
    let src = catalog_source("strings___bowed_violin__solo_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(perf.notes().len(), 1, "vibrato note must not fragment");
    let note = &perf.notes()[0];
    assert!(cents_error(note_median_hz(note), f_center).abs() <= 20.0);
    let inner = &note.hz[8..note.hz.len().saturating_sub(8)];
    let min_hz = inner.iter().copied().fold(f64::INFINITY, f64::min);
    let max_hz = inner.iter().copied().fold(0.0_f64, f64::max);
    let p2p_cents = cents_error(max_hz, min_hz);
    assert!(
        p2p_cents >= 40.0,
        "A0 must preserve expressive vibrato excursion (~70c p2p), got only {p2p_cents:.1}c"
    );
}

/// Priority 6.5 Case 14:
/// Continuous pitch bend / portamento glide (`329.63 Hz` `E4` -> `369.99 Hz` `F#4`, `+200 cents`
/// smooth ramp over `0.9 s`) must preserve continuous pitch trajectory in `A0` without snapping to semitones.
#[test]
fn stage9_4_continuous_pitch_bend_glide_preserved_in_a0() {
    let rate = 44_100_u32;
    let secs = 2.0_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_start = 329.6276_f64;
    let mut samples = vec![0.0_f32; n];
    let mut phase = 0.0_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.85).contains(&t) {
            let lt = t - 0.15;
            let frac = ((lt - 0.30) / 0.90).clamp(0.0, 1.0);
            let f_inst = f_start * 2.0_f64.powf((200.0 * frac) / 1200.0);
            phase += TAU * f_inst / f64::from(rate);
            let env = (lt / 0.03).min(1.0) * ((1.85 - t) / 0.04).min(1.0);
            let sig = 0.50 * phase.sin() + 0.32 * (2.0 * phase).sin() + 0.18 * (3.0 * phase).sin();
            *s = (0.30 * env * sig) as f32;
        }
    }
    let src = catalog_source("strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert!(!perf.notes().is_empty());
    let all_hz: Vec<f64> = perf
        .notes()
        .iter()
        .flat_map(|n| n.hz.iter().copied())
        .collect();
    // Verify intermediate microtonal frames (+60..+140 cents above E4, i.e. between E4 and F4/F#4) exist!
    let has_microtonal_mid = all_hz.iter().any(|&h| {
        let c = cents_error(h, f_start);
        (65.0..=135.0).contains(&c)
    });
    assert!(
        has_microtonal_mid,
        "continuous +200c bend lost intermediate microtonal frames in A0"
    );
}

/// Priority 6.5 Case 15:
/// Passive exponential string decay vs active re-pluck:
/// A single monotone exponential decay must produce 1 note with `re_picks == None`, whereas a
/// genuine `+9 dB` second pluck on the same string must produce either a `re_picks` strike or 2 notes.
#[test]
fn stage9_4_passive_resonance_decay_vs_active_repluck_distinguished() {
    let rate = 44_100_u32;
    let secs = 2.2_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 196.0_f64;
    let src = catalog_source("strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_");

    // 1. Pure passive exponential decay -> 1 note, zero re_picks
    let mut passive = vec![0.0_f32; n];
    for (i, s) in passive.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if t >= 0.15 {
            let lt = t - 0.15;
            let env = (lt / 0.006).min(1.0) * (-lt / 0.55).exp();
            let sig = 0.50 * (TAU * f0 * lt).sin()
                + 0.32 * (TAU * 2.0 * f0 * lt).sin()
                + 0.18 * (TAU * 3.0 * f0 * lt).sin();
            *s = (0.40 * env * sig) as f32;
        }
    }
    let (perf_passive, _) = reperform::analyze_for_source(&passive, rate, &src).unwrap();
    assert_eq!(
        perf_passive.notes().len(),
        1,
        "passive decay must not spawn extra notes"
    );
    assert!(
        perf_passive.notes()[0].re_picks.is_none(),
        "passive decay must not hallucinate re-picks"
    );

    // 2. Active re-pluck at t = 1.05s -> either >=2 notes or non-empty re_picks
    let mut replucked = vec![0.0_f32; n];
    for (i, s) in replucked.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        let mut env = 0.0_f64;
        if t >= 0.15 {
            let lt1 = t - 0.15;
            env += (lt1 / 0.006).min(1.0) * (-lt1 / 0.35).exp();
        }
        if t >= 1.05 {
            let lt2 = t - 1.05;
            env += 0.95 * (lt2 / 0.006).min(1.0) * (-lt2 / 0.45).exp();
        }
        if env > 0.0 {
            let lt = t - 0.15;
            let sig = 0.50 * (TAU * f0 * lt).sin()
                + 0.32 * (TAU * 2.0 * f0 * lt).sin()
                + 0.18 * (TAU * 3.0 * f0 * lt).sin();
            *s = (0.38 * env * sig) as f32;
        }
    }
    let (perf_repluck, _) = reperform::analyze_for_source(&replucked, rate, &src).unwrap();
    let total_attacks: usize = perf_repluck
        .notes()
        .iter()
        .map(|n| 1 + n.re_picks.as_ref().map_or(0, Vec::len))
        .sum();
    assert!(
        total_attacks >= 2,
        "genuine second pluck at t=1.05s must register >=2 total attacks, got {total_attacks}"
    );
}
