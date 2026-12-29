// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

//! Checkpoint9 (`SC-VALIDATE-01`) Stage 9.11 generalized clean-signal acoustic fundamental
//! regressions peeled as a self-contained leaf spoke from
//! `acoustic_fundamental_regressions.rs`.
//!
//! Covers `CSB-STR-04` (plucked acoustic guitar decay + fifth dyad), `CSB-BRS-01` (quiet
//! `pp` low brass `46.25 Hz` sustain), `CSB-KEY-01` (low struck piano missing-`H1` onset +
//! `E4` major triad half-root rejection), and `CSB-VOC-01` (soprano open-vowel `H2 > H1`
//! formant disambiguation + quiet breath micro-island trim).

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
