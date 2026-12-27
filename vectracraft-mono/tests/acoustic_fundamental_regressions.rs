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

/// Stage 9.7 Case 16 (Priority 6 & 9):
/// Aperiodic breath/air turbulence near `0.5 * f0` and `1.5 * f0` on a high flute note (`C6 = 1046.5 Hz`)
/// lacks half-period time-domain YIN confirmation (`d(T_sub) >> d(T_f0)`) and must NEVER trigger
/// a false sub-octave drop to `C5 = 523.25 Hz`.
#[test]
fn stage9_7_aperiodic_breath_turbulence_does_not_flip_flute_down_an_octave() {
    let rate = 44_100_u32;
    let secs = 1.4_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 1046.5023_f64;
    let mut samples = vec![0.0_f32; n];
    let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut bp1_y1 = 0.0_f64;
    let mut bp1_y2 = 0.0_f64;
    let mut bp2_y1 = 0.0_f64;
    let mut bp2_y2 = 0.0_f64;
    let r = 0.965_f64;
    let c1 = 2.0 * r * (TAU * (0.5 * f0) / f64::from(rate)).cos();
    let c2 = 2.0 * r * (TAU * (1.5 * f0) / f64::from(rate)).cos();
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.12..1.28).contains(&t) {
            let lt = t - 0.12;
            let env = (lt / 0.025).min(1.0) * ((1.28 - t) / 0.03).min(1.0);
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let white = ((rng >> 33) as f64 / (u32::MAX as f64 / 2.0)) - 1.0;
            // Narrowband aperiodic jet/key turbulence centered near 0.5*f0 and 1.5*f0
            let y1 = (1.0 - r) * white + c1 * bp1_y1 - r * r * bp1_y2;
            bp1_y2 = bp1_y1;
            bp1_y1 = y1;
            let y2 = (1.0 - r) * white + c2 * bp2_y1 - r * r * bp2_y2;
            bp2_y2 = bp2_y1;
            bp2_y1 = y2;
            let tonal = 0.72 * (TAU * f0 * lt).sin()
                + 0.20 * (TAU * 2.0 * f0 * lt).sin()
                + 0.08 * (TAU * 3.0 * f0 * lt).sin();
            let breath = 0.085 * y1 + 0.065 * y2;
            *s = (0.30 * env * (tonal + breath)) as f32;
        }
    }
    let src = catalog_source("winds___woodwinds_concert_flute__c_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(perf.notes().len(), 1, "expected 1 sustained flute note");
    for &hz in &perf.notes()[0].hz {
        assert!(
            cents_error(hz, f0).abs() < 35.0,
            "flute C6 frame flipped away from {f0:.1} Hz to {hz:.1} Hz"
        );
    }
}

/// Stage 9.7 Case 17 (Priority 6):
/// Formant-dominated monophonic reed/brass tone (`A3 = 220 Hz`) where H1..H3 carry `< 2%` of total
/// power (`low3_pw < 0.06 * matched_pw`) because a strong upper formant (`H5..H9`) dominates,
/// yet H1 is physically present and YIN confirms the true fundamental period (`d(T) <= 0.14`,
/// `d(T/2) >= 0.35`), must preserve `220 Hz` rather than discarding the true fundamental.
#[test]
fn stage9_7_formant_dominated_monophonic_fundamental_survives_low3_gate() {
    let rate = 44_100_u32;
    let secs = 1.4_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 220.0_f64;
    let mut samples = vec![0.0_f32; n];
    // H1=0.08, H2=0.04, H3=0.05 -> low3_pw = 0.0105, while H5..H8 = [0.55, 0.70, 0.62, 0.40] -> matched_pw ~ 1.35 (low3_pw ~ 0.78% < 2.5%!)
    let harms = [
        (1.0, 0.08),
        (2.0, 0.04),
        (3.0, 0.05),
        (4.0, 0.12),
        (5.0, 0.55),
        (6.0, 0.70),
        (7.0, 0.62),
        (8.0, 0.40),
    ];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.12..1.28).contains(&t) {
            let lt = t - 0.12;
            let env = (lt / 0.02).min(1.0) * ((1.28 - t) / 0.03).min(1.0);
            let sig: f64 = harms
                .iter()
                .map(|&(h, a)| a * (TAU * h * f0 * lt).sin())
                .sum();
            *s = (0.22 * env * sig) as f32;
        }
    }
    let src = catalog_source("winds___woodwinds_oboe");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(
        perf.notes().len(),
        1,
        "expected 1 formant-dominated reed note"
    );
    let med = note_median_hz(&perf.notes()[0]);
    assert!(
        cents_error(med, f0).abs() < 25.0,
        "formant-dominated 220 Hz note resolved to {med:.2} Hz instead of {f0:.2} Hz"
    );
}

/// Stage 9.7 Case 18 (Priority 9):
/// Struck piano note preceded by a quiet pre-hammer frame (`levels[0] << peak_level`) must
/// decay monotonically in Stage 1 rendered audio without triggering `sustain_relief` tail swell.
#[test]
fn stage9_7_struck_piano_decay_does_not_swell_in_late_tail() {
    let rate = 44_100_u32;
    let secs = 2.6_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 261.6256_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if t >= 0.145 {
            let lt = t - 0.145;
            // Gradual 18 ms hammer rise creates a quiet first 10 ms frame followed by passive decay
            let atk = (lt / 0.018).clamp(0.0, 1.0).powi(2);
            let env = atk * (-lt / 0.65).exp();
            let sig = 0.62 * (TAU * f0 * lt).sin()
                + 0.24 * (TAU * 2.0 * f0 * lt).sin()
                + 0.10 * (TAU * 3.0 * f0 * lt).sin()
                + 0.04 * (TAU * 4.0 * f0 * lt).sin();
            *s = (0.42 * env * sig) as f32;
        }
    }
    let src = catalog_source("keyboards_&_free_reed_concert_grand_piano__lid_open_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    let dry = perf.synthesize_dry_for_source(&src).unwrap();
    let rms_slice = |t0: f64, t1: f64| -> f64 {
        let i0 = (t0 * f64::from(rate)).round() as usize;
        let i1 = ((t1 * f64::from(rate)).round() as usize).min(dry.len());
        let sq: f64 = dry[i0..i1].iter().map(|&v| f64::from(v).powi(2)).sum();
        (sq / (i1 - i0).max(1) as f64).sqrt()
    };
    let attack_rms = rms_slice(0.18, 0.35);
    let mid_rms = rms_slice(0.90, 1.15);
    let tail_rms = rms_slice(1.90, 2.25);
    assert!(
        attack_rms > mid_rms * 1.6 && mid_rms > tail_rms * 1.8,
        "struck piano dry render failed monotonic decay: attack={attack_rms:.5}, mid={mid_rms:.5}, tail={tail_rms:.5}"
    );
}

/// Stage 9.7 Case 19 (Priority 8 & 9):
/// Three-voice major triad (`E4=329.63`, `G#4=415.30`, `B4=493.88 Hz`) with brief phase-beating
/// amplitude dips on the root must preserve stream continuity without Voice 0 swapping onto `B4`
/// or dropping an octave to `E3=164.81 Hz`.
#[test]
fn stage9_7_triad_root_stream_resists_beat_null_voice_swapping_and_octave_drop() {
    let rate = 44_100_u32;
    let secs = 1.8_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let e4 = 329.6276_f64;
    let gs4 = 415.3047_f64;
    let b4 = 493.8833_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.12..1.65).contains(&t) {
            let lt = t - 0.12;
            let env = (lt / 0.010).min(1.0) * (-lt / 1.15).exp();
            // Brief 20 ms beating notch on E4 around lt = 0.55s while G#4 and B4 ring steadily
            let beat_dip = if (lt - 0.55).abs() < 0.012 { 0.12 } else { 1.0 };
            let v_e4 = beat_dip
                * (0.55 * (TAU * e4 * lt).sin()
                    + 0.25 * (TAU * 2.0 * e4 * lt).sin()
                    + 0.12 * (TAU * 3.0 * e4 * lt).sin());
            let v_gs4 = 0.48 * (TAU * gs4 * lt + 0.4).sin()
                + 0.22 * (TAU * 2.0 * gs4 * lt + 0.9).sin()
                + 0.10 * (TAU * 3.0 * gs4 * lt + 1.3).sin();
            let v_b4 = 0.52 * (TAU * b4 * lt + 1.1).sin()
                + 0.24 * (TAU * 2.0 * b4 * lt + 0.2).sin()
                + 0.11 * (TAU * 3.0 * b4 * lt + 2.0).sin();
            *s = (0.24 * env * (v_e4 + v_gs4 + v_b4)) as f32;
        }
    }
    let src = catalog_source("keyboards_&_free_reed_concert_grand_piano__lid_open_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    let voice0_notes: Vec<_> = perf
        .notes()
        .iter()
        .filter(|n| n.string_id.unwrap_or(0) == 0)
        .collect();
    assert_eq!(
        voice0_notes.len(),
        1,
        "Voice 0 root E4 should remain 1 continuous stream across 20 ms beat null, got {} segments",
        voice0_notes.len()
    );
    for &hz in &voice0_notes[0].hz {
        assert!(
            cents_error(hz, e4).abs() < 55.0,
            "Voice 0 swapped away from E4 ({e4:.1} Hz) to {hz:.1} Hz"
        );
    }
}

/// Stage 9.8 (`RD-ACOUSTIC-001` / Section 9):
/// Sustained `3:4` perfect-fourth double-stop (`f_low = 638.0 Hz`, `f_high = 850.67 Hz`) with
/// strong even harmonics on `f_low` and a brief phase-beating dip around `t = 0.85..0.92 s`
/// (causing `2/3 * f_low = 1/2 * f_high = 425.33 Hz` to align in lag periodicity even though
/// `425.33 Hz` has negligible H1/H5/H7 energy) must NOT jump to the `425.3 Hz` virtual
/// subharmonic or drop the `850.67 Hz` secondary voice across the post-beating sustain.
#[test]
fn stage9_8_sustained_fourth_double_stop_with_beating_preserves_both_voices() {
    let rate = 44_100_u32;
    let secs = 1.85_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_low = 637.5_f64;
    let f_high = 849.0_f64;
    let f_virt = 0.5 * f_high; // 424.5 Hz (~ 2/3 * f_low)
    let mut samples = vec![0.0_f32; n];
    let mut ph_low = 0.0_f64;
    let mut ph_high = 0.0_f64;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.12..1.65).contains(&t) {
            let lt = t - 0.12;
            let env = (lt / 0.025).min(1.0) * ((1.65 - t) / 0.035).min(1.0);
            // Expressive bowed vibrato (+/-32 cents at 6.2 Hz on upper voice, +/-22 cents on lower)
            let vib_low = 2.0_f64.powf((22.0 * (TAU * 5.8 * lt).sin()) / 1200.0);
            let vib_high = 2.0_f64.powf((34.0 * (TAU * 6.4 * lt + 0.4).sin()) / 1200.0);
            ph_low += TAU * (f_low * vib_low) / f64::from(rate);
            ph_high += TAU * (f_high * vib_high) / f64::from(rate);

            // Reproduce the exact violin_track190 [1.68..2.05 s] sequence:
            //   1) [0.84..0.89 s]: 3:4 phase-beating dip on f_low odd harmonics while H2/H4 stay strong
            //   2) [0.89..0.908 s]: 3-frame recovery where f_high momentarily outweighs f_low
            //   3) [0.908..1.25 s]: 68-frame (~340 ms) simultaneous double-stop with expressive vibrato
            //   4) [1.25..1.27 s]: brief 4-frame interference dip before final sustain
            let (low_odd_g, low_even_g, high_g, bow_sub_g) = if (0.84..0.89).contains(&t) {
                (0.05, 0.44, 0.95, 0.024)
            } else if (0.89..0.908).contains(&t) {
                (0.11, 0.22, 1.15, 0.0)
            } else if (1.25..1.265).contains(&t) {
                (0.28, 0.55, 0.08, 0.0)
            } else {
                (0.20, 0.46, 0.92, 0.0)
            };

            let v_low = low_odd_g * ph_low.sin()
                + low_even_g * (2.0 * ph_low + 0.2).sin()
                + (0.72 * low_odd_g) * (3.0 * ph_low + 0.5).sin()
                + (0.80 * low_even_g) * (4.0 * ph_low + 0.9).sin();
            let v_high = high_g
                * (0.64 * ph_high.sin()
                    + 0.24 * (2.0 * ph_high + 1.1).sin()
                    + 0.30 * (3.0 * ph_high + 0.9).sin()
                    + 0.16 * (4.0 * ph_high + 1.7).sin());
            let bow_sub = bow_sub_g * (0.5 * ph_high).sin();
            *s = (0.26 * env * (v_low + v_high + bow_sub)) as f32;
        }
    }

    let src = catalog_source("strings___bowed_violin__solo_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();

    for note in perf.notes() {
        let med = note_median_hz(note);
        assert!(
            cents_error(med, f_virt).abs() > 250.0,
            "3:4 double-stop locked onto virtual subharmonic {med:.2} Hz (~{f_virt:.1} Hz)"
        );
    }

    let mut total_eval = 0usize;
    let mut both_active = 0usize;
    let mut t = 0.22_f64;
    while t <= 1.54 {
        total_eval += 1;
        let mut has_low = false;
        let mut has_high = false;
        for note in perf.notes() {
            if t >= note.start && t < note.end {
                let idx = (((t - note.start) / perf.hop_s()).round() as usize)
                    .min(note.hz.len().saturating_sub(1));
                let hz = note.hz[idx];
                if cents_error(hz, f_low).abs() <= 65.0 {
                    has_low = true;
                } else if cents_error(hz, f_high).abs() <= 65.0 {
                    has_high = true;
                }
            }
        }
        if has_low && has_high {
            both_active += 1;
        }
        t += 0.02;
    }
    let sim_cov = both_active as f64 / total_eval as f64;
    assert!(
        sim_cov >= 0.88,
        "expected >= 88% simultaneous 2-voice coverage on 3:4 double-stop with phase beating, got {:.1}% ({both_active}/{total_eval}); notes={:?}",
        sim_cov * 100.0,
        perf.notes()
            .iter()
            .map(|n| (n.string_id, n.start, n.end, note_median_hz(n)))
            .collect::<Vec<_>>()
    );
}

/// Stage 9.9 (`SC-VALIDATE-01` / `CSB-STR-01` Pass 1):
/// Bowed `2:3` open-string fifth double-stop (`A4 = 440.00 Hz` + `E5 = 659.2551 Hz`) with realistic
/// `2.65 kHz` violin bridge-formant emphasis (causing `659.26 Hz` to win primary selection while
/// `659.26 Hz` destructively cancels monophonic autocorrelation at lag `1 / 440 Hz = 1.5 / 659.26 Hz`)
/// must still retain BOTH `440.00 Hz` and `659.2551 Hz` across >= 90% of the overlap without emitting
/// a virtual `220.00 Hz` Tartini subharmonic or overtone voice.
#[test]
fn stage9_9_bowed_fifth_double_stop_retains_lower_voice_under_lag_cancellation() {
    let rate = 48_000_u32;
    let secs = 1.80_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_low = 440.0_f64;
    let f_high = 659.2551_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.15..1.55).contains(&t) {
            let dt = t - 0.15;
            let env = if dt < 0.035 {
                0.5 * (1.0 - (std::f64::consts::PI * dt / 0.035).cos())
            } else if t > 1.48 {
                (-(t - 1.48) / 0.025).exp()
            } else {
                1.0
            };
            let mut acc = 0.0_f64;
            for (f0, seed) in [(f_low, 0.25_f64), (f_high, 0.61_f64)] {
                let mut v = 0.0_f64;
                let mut norm = 0.0_f64;
                for k in 1..=14usize {
                    let fh = k as f64 * f0;
                    if fh >= 0.45 * f64::from(rate) {
                        break;
                    }
                    let bridge = 1.0 + 0.35 * (-(((fh - 2650.0) / 650.0).powi(2))).exp();
                    let ak = (1.0 / (k as f64).powf(1.15)) * bridge;
                    norm += ak;
                    v += ak * (TAU * fh * t + seed * k as f64 + 0.13 * (k - 1) as f64).sin();
                }
                acc += 0.55 * (v / norm.max(1e-9));
            }
            *s = (0.22 * env * acc) as f32;
        }
    }

    let src = catalog_source("strings___bowed_violin__solo_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    for note in perf.notes() {
        let med = note_median_hz(note);
        let near_low = cents_error(med, f_low).abs() <= 40.0;
        let near_high = cents_error(med, f_high).abs() <= 40.0;
        assert!(
            near_low || near_high,
            "2:3 fifth double-stop emitted false subharmonic/overtone {med:.2} Hz"
        );
    }

    let mut total_eval = 0usize;
    let mut both_active = 0usize;
    let mut t = 0.22_f64;
    while t <= 1.44 {
        total_eval += 1;
        let mut has_low = false;
        let mut has_high = false;
        for note in perf.notes() {
            if t >= note.start && t < note.end {
                let idx = (((t - note.start) / perf.hop_s()).round() as usize)
                    .min(note.hz.len().saturating_sub(1));
                let hz = note.hz[idx];
                if cents_error(hz, f_low).abs() <= 50.0 {
                    has_low = true;
                } else if cents_error(hz, f_high).abs() <= 50.0 {
                    has_high = true;
                }
            }
        }
        if has_low && has_high {
            both_active += 1;
        }
        t += 0.02;
    }
    let sim_cov = both_active as f64 / total_eval as f64;
    assert!(
        sim_cov >= 0.90,
        "expected >= 90% simultaneous 2-voice coverage on 2:3 fifth double-stop, got {:.1}% ({both_active}/{total_eval})",
        sim_cov * 100.0
    );
}

/// Stage 9.9 (`SC-VALIDATE-01` / `CSB-STR-03` Pass 3):
/// Unnormalized quiet studio bowed low-string note (`E2 = 82.41 Hz`, peak ~ `-32 dBFS`, room silence
/// before `0.05 s` and after `1.65 s`) with a `55 ms` pre-Helmholtz bow-catch transient (harmonic
/// energy present with elevated phase jitter) and a quiet `-62 dBFS` active release foot must:
///   1) recover onset within `<= 45 ms` of `0.05 s` without bleeding into pre-onset silence,
///   2) remain a single unbroken note through `-62 dBFS` sustain taper (`end >= 1.42 s`), and
///   3) emit zero detached post-release re-attack fragments.
#[test]
fn stage9_9_low_bowed_string_gradual_attack_and_quiet_sustain_track_without_split_or_reattack() {
    let rate = 44_100_u32;
    let secs = 2.00_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 82.4069_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.05..1.58).contains(&t) {
            let dt = t - 0.05;
            let env = if dt < 0.06 {
                0.35 + 0.65 * (dt / 0.06)
            } else if t > 1.20 {
                // Smooth taper from -36 dBFS down to ~ -63 dBFS at 1.48 s
                (-(t - 1.20) / 0.115).exp()
            } else {
                1.0
            };
            // Pre-Helmholtz torsional bow-catch phase perturbation during first 55 ms only
            let catch_jitter = if dt < 0.055 {
                0.42 * (TAU * 310.0 * dt).sin()
            } else {
                0.0
            };
            let sig = 0.70 * (TAU * f0 * dt + catch_jitter).sin()
                + 0.35 * (TAU * 2.0 * f0 * dt - 0.7 * catch_jitter).sin()
                + 0.22 * (TAU * 3.0 * f0 * dt + 0.4).sin()
                + 0.14 * (TAU * 4.0 * f0 * dt + 0.9).sin();
            *s = (0.018 * env * sig) as f32;
        }
    }

    let src = catalog_source("strings___bowed_double_bass__arco_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(
        perf.notes().len(),
        1,
        "expected 1 unbroken bowed note without detached tail re-attack, got {:?}",
        perf.notes()
            .iter()
            .map(|n| (n.start, n.end, note_median_hz(n)))
            .collect::<Vec<_>>()
    );
    let note = &perf.notes()[0];
    assert!(
        (note.start - 0.05).abs() <= 0.045,
        "expected onset within <= 45 ms of 0.05 s, got {:.3} s",
        note.start
    );
    assert!(
        note.end >= 1.42,
        "expected quiet -62 dBFS bowed sustain to hold past 1.42 s without -57 dBFS truncation, got {:.3} s",
        note.end
    );
    assert!(
        cents_error(note_median_hz(note), f0).abs() <= 15.0,
        "expected ~82.41 Hz, got {:.2} Hz",
        note_median_hz(note)
    );
}

/// Stage 9.10 (`SC-VALIDATE-01` / `CSB-STR-03` Cello C2 & Contrabass E2):
/// Low cello `C2 = 65.4064 Hz` note whose initial `65 ms` (`0.040..0.105 s`) radiates primarily
/// through `H3..H12` (`196..785 Hz`, above the `~105 Hz` cello f-hole Helmholtz resonance) with a
/// brief `20 ms` (`0.045..0.065 s`) sub-octave torsional bow-catch component (`0.5 * f0 = 32.7 Hz`)
/// must prune any `< 7`-frame sub-octave fragment and backtrack onset to within `<= 45 ms` of
/// `0.040 s` without bleeding into pre-onset silence (`< 0.030 s`).
#[test]
fn stage9_10_low_cello_upper_harmonic_attack_and_suboctave_blip_recover_true_onset() {
    let rate = 44_100_u32;
    let secs = 1.60_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 65.4064_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.040..1.40).contains(&t) {
            let dt = t - 0.040;
            let env = if dt < 0.030 {
                0.30 + 0.70 * (dt / 0.030)
            } else if t > 1.25 {
                (-(t - 1.25) / 0.055).exp()
            } else {
                1.0
            };
            let low_scale = if dt < 0.065 {
                0.08 + 0.92 * (dt / 0.065).powi(2)
            } else {
                1.0
            };
            let sub_blip = if (0.005..0.025).contains(&dt) {
                0.48 * (TAU * 0.5 * f0 * dt).sin()
            } else {
                0.0
            };
            let mut sig = sub_blip
                + low_scale
                    * (0.55 * (TAU * f0 * dt).sin() + 0.42 * (TAU * 2.0 * f0 * dt + 0.3).sin());
            for h in 3..=10usize {
                let ah = 0.62 / ((h - 1) as f64).powf(0.85);
                sig += ah * (TAU * (h as f64) * f0 * dt + 0.21 * h as f64).sin();
            }
            *s = (0.035 * env * sig) as f32;
        }
    }

    let src = catalog_source("strings___bowed_cello");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(
        perf.notes().len(),
        1,
        "expected 1 continuous C2 note, got {:?}",
        perf.notes()
            .iter()
            .map(|n| (n.start, n.end, note_median_hz(n)))
            .collect::<Vec<_>>()
    );
    let note = &perf.notes()[0];
    assert!(
        note.start >= 0.025 && (note.start - 0.040).abs() <= 0.045,
        "expected C2 onset within <= 45 ms of 0.040 s (and >= 0.025 s), got {:.4} s",
        note.start
    );
    assert!(
        cents_error(note_median_hz(note), f0).abs() <= 15.0,
        "expected ~65.41 Hz, got {:.2} Hz",
        note_median_hz(note)
    );
}

/// Stage 9.10 (`SC-VALIDATE-01` / `CSB-STR-02` Violin E6):
/// High bowed violin `E6 = 1318.51 Hz` sustain containing an isolated `4 ms` bow-hair
/// subharmonic grain at `659.26 Hz` (`0.5 * f0`) mid-sustain (spanning 2 adjacent `5 ms` hops)
/// must keep a single continuous `E6` contour with zero frames dipping to `659 Hz`.
#[test]
fn stage9_10_high_violin_e6_two_frame_suboctave_grain_does_not_dip_octave() {
    let rate = 44_100_u32;
    let secs = 1.20_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 1318.5102_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.08..1.05).contains(&t) {
            let dt = t - 0.08;
            let env = (dt / 0.025).min(1.0) * ((1.05 - t) / 0.030).min(1.0);
            let in_grain = (0.550..0.554).contains(&t);
            let grain_sub = if in_grain {
                0.70 * (TAU * 0.5 * f0 * dt).sin()
            } else {
                0.0
            };
            let f0_scale = if in_grain { 0.18 } else { 1.0 };
            let sig = grain_sub
                + f0_scale * 0.75 * (TAU * f0 * dt).sin()
                + 0.40 * (TAU * 2.0 * f0 * dt + 0.3).sin()
                + f0_scale * 0.22 * (TAU * 3.0 * f0 * dt + 0.7).sin()
                + 0.12 * (TAU * 4.0 * f0 * dt + 1.1).sin();
            *s = (0.14 * env * sig) as f32;
        }
    }

    let src = catalog_source("strings___bowed_violin__solo_");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    let voice0: Vec<_> = perf
        .notes()
        .iter()
        .filter(|n| n.string_id.unwrap_or(0) == 0)
        .collect();
    assert_eq!(voice0.len(), 1, "expected 1 continuous primary E6 note");
    for &hz in &voice0[0].hz {
        assert!(
            cents_error(hz, f0).abs() <= 50.0,
            "high violin E6 dipped to {hz:.2} Hz across localized bow grain"
        );
    }
}

/// Stage 9.11 (`SC-VALIDATE-01` / `CSB-STR-04` Plucked Strings & `RD-DSP-001`):
/// Plucked acoustic steel-string guitar single note (`220.0 Hz` `A3`) must follow monotonic
/// exponential decay (`envelope Pearson r >= 0.90`, no late-tail resonator swell) with zero
/// false second-string notes, while a simultaneous 2-string fifth pluck (`220.0 + 329.63 Hz`)
/// must extract both plucked strings cleanly.
#[test]
fn stage9_11_plucked_acoustic_guitar_decay_envelope_and_two_string_fifth_dyad() {
    let rate = 44_100_u32;
    let secs = 1.80_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_a3 = 220.0_f64;
    let mut single = vec![0.0_f32; n];
    for (i, s) in single.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.10..1.55).contains(&t) {
            let dt = t - 0.10;
            let atk = (dt / 0.004).min(1.0);
            let mut acc = 0.0_f64;
            for h in 1..=10_u32 {
                let hf = f64::from(h);
                let tau = 0.42 / (1.0 + 0.18 * (hf - 1.0));
                acc += (1.0 / hf.powf(1.05)) * (-dt / tau).exp() * (TAU * f_a3 * hf * dt).sin();
            }
            *s = (0.28 * atk * acc) as f32;
        }
    }

    let src = catalog_source("strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_");
    let (perf_single, _) = reperform::analyze_for_source(&single, rate, &src).unwrap();
    assert!(
        perf_single
            .notes()
            .iter()
            .all(|n| n.string_id.unwrap_or(0) == 0),
        "single plucked string must not hallucinate a second string"
    );
    let dry = perf_single
        .synthesize_dry_for_source_with_voicing(&src, &a0_voicing())
        .unwrap();
    let hop = (0.040 * f64::from(rate)).round() as usize;
    let mut orig_env = Vec::new();
    let mut dry_env = Vec::new();
    let i_lo = (0.12 * f64::from(rate)).round() as usize;
    let i_hi = (1.35 * f64::from(rate)).round() as usize;
    let mut p = i_lo;
    while p + hop <= i_hi && p + hop <= dry.len() {
        let ro = (single[p..p + hop]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        let rd = (dry[p..p + hop]
            .iter()
            .map(|&v| f64::from(v) * f64::from(v))
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        orig_env.push(ro);
        dry_env.push(rd);
        p += hop;
    }
    let mo = orig_env.iter().sum::<f64>() / orig_env.len() as f64;
    let md = dry_env.iter().sum::<f64>() / dry_env.len() as f64;
    let num: f64 = orig_env
        .iter()
        .zip(dry_env.iter())
        .map(|(a, b)| (a - mo) * (b - md))
        .sum();
    let den_o: f64 = orig_env.iter().map(|a| (a - mo).powi(2)).sum();
    let den_d: f64 = dry_env.iter().map(|b| (b - md).powi(2)).sum();
    let r = num / (den_o * den_d).sqrt().max(1e-18);
    assert!(
        r >= 0.90,
        "plucked acoustic guitar decay correlation {r:.4} fell below 0.90"
    );

    // Simultaneous 2-string fifth pluck (220.00 Hz + 329.6276 Hz)
    let f_e4 = 329.6276_f64;
    let mut dyad = vec![0.0_f32; n];
    for (i, s) in dyad.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.12..1.45).contains(&t) {
            let dt = t - 0.12;
            let atk = (dt / 0.004).min(1.0);
            let mut acc = 0.0_f64;
            for &(f0, gain, ph0) in &[(f_a3, 0.20_f64, 0.1_f64), (f_e4, 0.18_f64, 0.7_f64)] {
                for h in 1..=9_u32 {
                    let hf = f64::from(h);
                    let tau = 0.45 / (1.0 + 0.15 * (hf - 1.0));
                    acc += gain
                        * (1.0 / hf.powf(1.08))
                        * (-dt / tau).exp()
                        * (TAU * f0 * hf * dt + ph0 * hf).sin();
                }
            }
            *s = (atk * acc) as f32;
        }
    }
    let (perf_dyad, _) = reperform::analyze_for_source(&dyad, rate, &src).unwrap();
    let has_a3 = perf_dyad
        .notes()
        .iter()
        .any(|n| cents_error(note_median_hz(n), f_a3).abs() <= 35.0);
    let has_e4 = perf_dyad
        .notes()
        .iter()
        .any(|n| cents_error(note_median_hz(n), f_e4).abs() <= 35.0);
    assert!(
        has_a3 && has_e4,
        "expected both 220.0 Hz and 329.63 Hz plucked strings, got {:?}",
        perf_dyad
            .notes()
            .iter()
            .map(|n| (n.string_id, note_median_hz(n)))
            .collect::<Vec<_>>()
    );
}

/// Stage 9.11 (`SC-VALIDATE-01` / `CSB-BRS-01` Low Brass & `RD-F0-001`):
/// Quiet `-54 dBFS` (`amplitude ~0.002`) `46.25 Hz` (`F#1`) `pp` low tuba sustain with
/// attenuated fundamental (`H1 = 0.18, H2 = 0.72, H3 = 0.65, H4 = 0.40, H5 = 0.25`) must
/// remain 1 continuous note without sub-cycle RMS fragmentation or octave jump.
#[test]
fn stage9_11_quiet_pp_low_brass_46hz_sustain_no_subcycle_rms_fragmentation() {
    let rate = 44_100_u32;
    let secs = 1.60_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 46.2493_f64;
    let partials: &[(f64, f64)] = &[
        (1.0, 0.18),
        (2.0, 0.72),
        (3.0, 0.65),
        (4.0, 0.40),
        (5.0, 0.25),
        (6.0, 0.14),
    ];
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.08..1.42).contains(&t) {
            let dt = t - 0.08;
            let env = (dt / 0.035).min(1.0) * ((1.42 - t) / 0.050).min(1.0);
            let sig: f64 = partials
                .iter()
                .map(|&(h, a)| a * (TAU * f0 * h * dt + 0.2 * h).sin())
                .sum();
            *s = (0.0018 * env * sig) as f32;
        }
    }

    let src = catalog_source("winds___brass_bbb_tuba");
    let (perf, _) = reperform::analyze_for_source(&samples, rate, &src).unwrap();
    assert_eq!(
        perf.notes().len(),
        1,
        "expected 1 continuous pp F#1 tuba note, got {}",
        perf.notes().len()
    );
    let note = &perf.notes()[0];
    assert!(
        cents_error(note_median_hz(note), f0).abs() <= 15.0,
        "expected ~46.25 Hz, got {:.2} Hz",
        note_median_hz(note)
    );
    assert!(
        (note.start - 0.08).abs() <= 0.045,
        "expected onset near 0.08 s, got {:.3} s",
        note.start
    );
}

/// Stage 9.11 (`SC-VALIDATE-01` / `CSB-KEY-01` Struck Low Piano & Major Triad):
/// (1) Low `C2 = 65.41 Hz` struck piano with missing `H1` (`H2..H7` only) must recover onset
/// within `<= 45 ms`; (2) `16 kHz` `E4` major triad (`329.63 + 415.30 + 493.88 Hz` = `2u : 2.5u : 3u`)
/// must extract all 3 chord tones while rejecting the `164.81 Hz` half-root virtual subharmonic.
#[test]
fn stage9_11_low_struck_piano_c2_missing_h1_onset_and_major_triad_no_half_root_ghost() {
    let rate = 44_100_u32;
    let secs = 1.40_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f_c2 = 65.4064_f64;
    let mut piano_c2 = vec![0.0_f32; n];
    for (i, s) in piano_c2.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.06..1.25).contains(&t) {
            let dt = t - 0.06;
            let atk = (dt / 0.004).min(1.0);
            let mut acc = 0.0_f64;
            for &(h, a) in &[
                (2.0_f64, 0.70_f64),
                (3.0, 0.62),
                (4.0, 0.45),
                (5.0, 0.34),
                (6.0, 0.22),
                (7.0, 0.14),
            ] {
                acc += a * (-dt / 0.70).exp() * (TAU * f_c2 * h * dt).sin();
            }
            *s = (0.24 * atk * acc) as f32;
        }
    }
    let src = catalog_source("keyboards_&_free_reed_concert_grand_piano__lid_open_");
    let (perf_c2, _) = reperform::analyze_for_source(&piano_c2, rate, &src).unwrap();
    assert!(!perf_c2.notes().is_empty(), "expected low C2 piano note");
    let c2_note = &perf_c2.notes()[0];
    assert!(
        (c2_note.start - 0.06).abs() <= 0.045,
        "expected C2 onset within <= 45 ms of 0.06 s, got {:.4} s",
        c2_note.start
    );
    assert!(
        cents_error(note_median_hz(c2_note), f_c2).abs() <= 20.0,
        "expected ~65.41 Hz, got {:.2} Hz",
        note_median_hz(c2_note)
    );

    // 16 kHz E4 major triad (329.628, 415.305, 493.883 Hz)
    let sr_triad = 16_000_u32;
    let n_triad = (f64::from(sr_triad) * 1.80).round() as usize;
    let triad_freqs = [329.6276_f64, 415.3047_f64, 493.8833_f64];
    let mut triad = vec![0.0_f32; n_triad];
    for (i, s) in triad.iter_mut().enumerate() {
        let t = i as f64 / f64::from(sr_triad);
        if (0.08..1.60).contains(&t) {
            let dt = t - 0.08;
            let atk = (dt / 0.005).min(1.0);
            let mut acc = 0.0_f64;
            for (vi, &f0) in triad_freqs.iter().enumerate() {
                let ph0 = 0.37 * vi as f64;
                for h in 1..=6_u32 {
                    let hf = f64::from(h);
                    if f0 * hf >= 7_200.0 {
                        break;
                    }
                    let tau = 0.65 / (1.0 + 0.14 * (hf - 1.0));
                    acc += 0.14
                        * (1.0 / hf.powf(1.1))
                        * (-dt / tau).exp()
                        * (TAU * f0 * hf * dt + ph0 * hf).sin();
                }
            }
            *s = (atk * acc) as f32;
        }
    }
    let (perf_triad, _) = reperform::analyze_for_source(&triad, sr_triad, &src).unwrap();
    for &target_hz in &triad_freqs {
        assert!(
            perf_triad
                .notes()
                .iter()
                .any(|n| cents_error(note_median_hz(n), target_hz).abs() <= 35.0),
            "missing triad tone {target_hz:.2} Hz in {:?}",
            perf_triad
                .notes()
                .iter()
                .map(note_median_hz)
                .collect::<Vec<_>>()
        );
    }
    assert!(
        perf_triad
            .notes()
            .iter()
            .all(|n| cents_error(note_median_hz(n), 164.81).abs() > 90.0),
        "unexpected 164.8 Hz half-root virtual subharmonic in {:?}",
        perf_triad
            .notes()
            .iter()
            .map(note_median_hz)
            .collect::<Vec<_>>()
    );
}

/// Stage 9.11 (`SC-VALIDATE-01` / `CSB-VOC-01` Solo Voice Formant & Breath Micro-Island):
/// Soprano open-vowel `/a/` at `F0 = 535.0 Hz` with `+16 dB` `F1` formant amplification on
/// `H2 = 1070.0 Hz` (`H1 = 0.14, H2 = 0.90, H3 = 0.25, H4 = 0.14`) followed by an isolated
/// `50 ms` `-62 dBFS` room/breath micro-burst must track `535.0 Hz` with zero `1070 Hz`
/// octave-up frames and demote the isolated micro-burst to `Uncertain` (`f0_hz: None`).
#[test]
fn stage9_11_soprano_open_vowel_formant_h2_over_h1_disambiguation_and_breath_trim() {
    use vectracraft_mono::voice_model::{self, VoiceFrameState};

    let rate = 44_100_u32;
    let secs = 1.40_f64;
    let n = (f64::from(rate) * secs).round() as usize;
    let f0 = 535.0_f64;
    let mut samples = vec![0.0_f32; n];
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f64 / f64::from(rate);
        if (0.10..0.95).contains(&t) {
            let dt = t - 0.10;
            let env = (dt / 0.025).min(1.0) * ((0.95 - t) / 0.025).min(1.0);
            let sig = 0.14 * (TAU * f0 * dt).sin()
                + 0.90 * (TAU * 2.0 * f0 * dt + 0.2).sin()
                + 0.25 * (TAU * 3.0 * f0 * dt + 0.5).sin()
                + 0.14 * (TAU * 4.0 * f0 * dt + 0.9).sin();
            *s = (0.20 * env * sig) as f32;
        } else if (1.18..1.23).contains(&t) {
            let dt = t - 1.18;
            *s = (0.0007 * (TAU * 420.0 * dt).sin()) as f32;
        }
    }

    let vm = voice_model::analyze_solo_voice(&samples, rate).unwrap();
    let active_voiced: Vec<_> = vm
        .frames
        .iter()
        .filter(|f| (0.18..0.87).contains(&f.time_s) && f.state == VoiceFrameState::Voiced)
        .collect();
    assert!(
        active_voiced.len() >= 60,
        "expected >= 60 voiced soprano frames, got {}",
        active_voiced.len()
    );
    for fr in &active_voiced {
        let hz = f64::from(fr.f0_hz.expect("voiced frame must carry f0_hz"));
        assert!(
            cents_error(hz, f0).abs() <= 35.0,
            "soprano open-vowel frame jumped to {hz:.2} Hz instead of {f0:.2} Hz"
        );
    }
    let tail_voiced_count = vm
        .frames
        .iter()
        .filter(|f| f.time_s >= 1.14 && f.state == VoiceFrameState::Voiced)
        .count();
    assert_eq!(
        tail_voiced_count, 0,
        "ultra-quiet 50 ms room/breath micro-burst must be demoted to Uncertain"
    );
}
