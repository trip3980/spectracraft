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
use vectracraft_mono::reperform;
use vectracraft_mono::studio_catalog;

fn catalog_source(id: &str) -> studio_catalog::SourceEntry {
    studio_catalog::source_catalog()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("missing catalog source id '{id}'"))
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
