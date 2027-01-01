// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Deterministic zero-download Tier-1 acoustic physics probes and accuracy verifiers
//! for `crates/vx-qa/src/baseline_repeatability.rs`.

use crate::Result;
use std::f64::consts::TAU;
use vx_reperform::reperform::Note;

use super::RepeatabilityVoiceFrame;

pub(super) fn note_median_hz(note: &Note) -> Option<f64> {
    let mut hzs: Vec<f64> = note
        .hz
        .iter()
        .copied()
        .filter(|h| h.is_finite() && *h > 0.0)
        .collect();
    if hzs.is_empty() {
        return None;
    }
    hzs.sort_by(f64::total_cmp);
    Some(hzs[hzs.len() / 2])
}

pub(super) fn cents_error(measured_hz: f64, reference_hz: f64) -> f64 {
    if !measured_hz.is_finite()
        || measured_hz <= 0.0
        || !reference_hz.is_finite()
        || reference_hz <= 0.0
    {
        return f64::INFINITY;
    }
    1200.0 * (measured_hz / reference_hz).log2()
}

pub(super) fn pearson_r(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 || a[..n].iter().any(|v| !v.is_finite()) || b[..n].iter().any(|v| !v.is_finite()) {
        return 0.0;
    }
    let nf = n as f64;
    let ma = a[..n].iter().sum::<f64>() / nf;
    let mb = b[..n].iter().sum::<f64>() / nf;
    let mut num = 0.0_f64;
    let mut da = 0.0_f64;
    let mut db = 0.0_f64;
    for i in 0..n {
        let xa = a[i] - ma;
        let xb = b[i] - mb;
        num += xa * xb;
        da += xa * xa;
        db += xb * xb;
    }
    let den = da.sqrt() * db.sqrt();
    if !da.is_finite() || !db.is_finite() || !den.is_finite() || !num.is_finite() || den <= 1e-18 {
        0.0
    } else {
        (num / den).clamp(-1.0, 1.0)
    }
}

pub(super) fn rms_envelope(
    samples: &[f32],
    start_idx: usize,
    end_idx: usize,
    hop: usize,
) -> Vec<f64> {
    let mut out = Vec::new();
    if hop == 0 {
        return out;
    }
    let end = end_idx.min(samples.len());
    let mut p = start_idx.min(end);
    while p.saturating_add(hop) <= end {
        let sum_sq: f64 = samples[p..p + hop]
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { f64::from(s) } else { 0.0 };
                v * v
            })
            .sum();
        out.push((sum_sq / hop as f64).sqrt());
        p += hop;
    }
    out
}

fn has_dual_voice_overlap(notes: &[Note], f1: f64, f2: f64, t_lo: f64, t_hi: f64) -> bool {
    let v1_ok = notes.iter().any(|n| {
        n.end > t_lo
            && n.start < t_hi
            && note_median_hz(n).is_some_and(|hz| cents_error(hz, f1).abs() <= 35.0)
    });
    let v2_ok = notes.iter().any(|n| {
        n.end > t_lo
            && n.start < t_hi
            && note_median_hz(n).is_some_and(|hz| cents_error(hz, f2).abs() <= 35.0)
    });
    v1_ok && v2_ok
}

#[allow(clippy::too_many_arguments)]
fn synthesize_harmonic_segment(
    buf: &mut [f32],
    rate: u32,
    t_start: f64,
    t_end: f64,
    f0: f64,
    partials: &[(f64, f64)],
    gain: f64,
    atk_s: f64,
    rel_s: f64,
    decay_tau: Option<f64>,
) {
    let fs = f64::from(rate);
    for (i, sample) in buf.iter_mut().enumerate() {
        let t = i as f64 / fs;
        if t < t_start || t >= t_end {
            continue;
        }
        let dt = t - t_start;
        let rem = t_end - t;
        let env = (dt / atk_s).min(1.0) * (rem / rel_s).min(1.0);
        let mut acc = 0.0_f64;
        for &(h, amp) in partials {
            if f0 * h >= 0.5 * fs {
                continue;
            }
            let decay = match decay_tau {
                Some(tau0) => (-dt / (tau0 / (1.0 + 0.18 * (h - 1.0)))).exp(),
                None => 1.0,
            };
            acc += amp * decay * (TAU * f0 * h * dt + 0.17 * h).sin();
        }
        *sample += (gain * env * acc) as f32;
    }
}

pub struct ProbeSpec {
    pub rate: u32,
    pub catalog_source_id: &'static str,
    pub samples: Vec<f32>,
}

pub fn build_probe(probe_id: &str) -> Result<ProbeSpec> {
    match probe_id {
        "bowed_violin_a4_and_fifth_overlap" => {
            let rate = 48_000_u32;
            let mut s = vec![0.0_f32; (rate as usize) * 3];
            let p: &[(f64, f64)] = &[
                (1.0, 0.55),
                (2.0, 0.80),
                (3.0, 0.45),
                (4.0, 0.25),
                (5.0, 0.15),
                (6.0, 0.10),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.15, 1.08, 440.0, p, 0.12, 0.035, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 440.0, p, 0.11, 0.035, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 659.2551, p, 0.10, 0.035, 0.04, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "strings___bowed_violin__solo_",
                samples: s,
            })
        }
        "bowed_violin_e6_grain_and_fourth_overlap" => {
            let rate = 48_000_u32;
            let mut s = vec![0.0_f32; (rate as usize) * 3];
            let p: &[(f64, f64)] = &[
                (1.0, 0.45),
                (2.0, 0.85),
                (3.0, 0.42),
                (4.0, 0.22),
                (5.0, 0.12),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.15, 1.08, 638.0, p, 0.12, 0.030, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 638.0, p, 0.11, 0.030, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 850.67, p, 0.11, 0.030, 0.04, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "strings___bowed_violin__solo_",
                samples: s,
            })
        }
        "bowed_low_cello_and_contrabass_attack" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.8) as usize];
            let p: &[(f64, f64)] = &[
                (1.0, 0.22),
                (2.0, 0.80),
                (3.0, 0.65),
                (4.0, 0.35),
                (5.0, 0.20),
                (6.0, 0.12),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.10, 1.55, 65.4064, p, 0.14, 0.080, 0.05, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "strings___bowed_cello",
                samples: s,
            })
        }
        "plucked_guitar_decay_and_fifth_overlap" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.8) as usize];
            let mut partials = Vec::new();
            for h in 1..=10_u32 {
                let hf = f64::from(h);
                partials.push((hf, 1.0 / hf.powf(1.05)));
            }
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                220.0,
                &partials,
                0.28,
                0.004,
                0.02,
                Some(0.42),
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id:
                    "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_",
                samples: s,
            })
        }
        "woodwind_breath_flute_and_weak_h1_reed" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.6) as usize];
            let p: &[(f64, f64)] = &[
                (1.0, 0.12),
                (2.0, 0.96),
                (3.0, 0.34),
                (4.0, 0.24),
                (5.0, 0.12),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.08, 1.40, 330.0, p, 0.18, 0.025, 0.04, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "winds___woodwinds_bassoon",
                samples: s,
            })
        }
        "brass_quiet_pp_46hz_tuba" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.6) as usize];
            let p: &[(f64, f64)] = &[
                (1.0, 0.18),
                (2.0, 0.72),
                (3.0, 0.65),
                (4.0, 0.40),
                (5.0, 0.25),
                (6.0, 0.14),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.08, 1.42, 46.2493, p, 0.0018, 0.035, 0.05, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "winds___brass_bbb_tuba",
                samples: s,
            })
        }
        "keyboard_piano_c2_and_e4_major_triad" => {
            let rate = 16_000_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.8) as usize];
            let p: &[(f64, f64)] = &[(1.0, 0.85), (2.0, 0.40), (3.0, 0.20), (4.0, 0.10)];
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                329.6276,
                p,
                0.11,
                0.008,
                0.03,
                Some(0.95),
            );
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                415.3047,
                p,
                0.10,
                0.008,
                0.03,
                Some(0.90),
            );
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                493.8833,
                p,
                0.10,
                0.008,
                0.03,
                Some(0.88),
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "keyboards_&_free_reed_concert_grand_piano__lid_open_",
                samples: s,
            })
        }
        "solo_voice_formant_h2_over_h1" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.4) as usize];
            let p: &[(f64, f64)] = &[(1.0, 0.14), (2.0, 0.90), (3.0, 0.25), (4.0, 0.14)];
            synthesize_harmonic_segment(
                &mut s, rate, 0.10, 0.95, 535.0, p, 0.20, 0.025, 0.025, None,
            );
            // Quiet trailing micro-burst that must NOT become voiced.
            synthesize_harmonic_segment(
                &mut s,
                rate,
                1.18,
                1.23,
                420.0,
                &[(1.0, 1.0)],
                0.0007,
                0.002,
                0.002,
                None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "female_female_soprano_voice",
                samples: s,
            })
        }
        other => Err(format!("Unknown deterministic_probe_id '{other}'").into()),
    }
}

pub(super) fn evaluate_probe_accuracy(
    probe_id: &str,
    notes: &[Note],
    voice_frames: Option<&[RepeatabilityVoiceFrame]>,
    orig: &[f32],
    dry: &[f32],
    rate: u32,
) -> (Vec<String>, String) {
    let mut failures = Vec::new();
    let summary = match probe_id {
        "bowed_violin_a4_and_fifth_overlap" => {
            let seg1 = notes.iter().any(|n| {
                n.start < 0.8
                    && note_median_hz(n).is_some_and(|hz| cents_error(hz, 440.0).abs() <= 20.0)
            });
            let seg2 = has_dual_voice_overlap(notes, 440.0, 659.2551, 1.4, 2.3);
            if !seg1 {
                failures.push("Segment 1 A4 (440 Hz) note missing or >20c off".into());
            }
            if !seg2 {
                failures.push("Segment 2 fifth overlap (440 + 659.26 Hz) incomplete".into());
            }
            format!(
                "seg1_a4_ok={seg1}, seg2_fifth_dual_ok={seg2}, notes={}",
                notes.len()
            )
        }
        "bowed_violin_e6_grain_and_fourth_overlap" => {
            let seg1 = notes.iter().any(|n| {
                n.start < 0.8
                    && note_median_hz(n).is_some_and(|hz| cents_error(hz, 638.0).abs() <= 20.0)
            });
            let seg2 = has_dual_voice_overlap(notes, 638.0, 850.67, 1.4, 2.3);
            if !seg1 {
                failures.push("Segment 1 Eb5 (638 Hz) note missing or >20c off".into());
            }
            if !seg2 {
                failures.push("Segment 2 fourth overlap (638 + 850.67 Hz) incomplete".into());
            }
            format!(
                "seg1_638_ok={seg1}, seg2_fourth_dual_ok={seg2}, notes={}",
                notes.len()
            )
        }
        "bowed_low_cello_and_contrabass_attack" => {
            let ok = notes.len() == 1
                && note_median_hz(&notes[0])
                    .is_some_and(|hz| cents_error(hz, 65.4064).abs() <= 20.0);
            if !ok {
                failures.push(format!(
                    "Expected 1 low cello C2 (65.41 Hz) note, got {} note(s)",
                    notes.len()
                ));
            }
            let med = notes.first().and_then(note_median_hz).unwrap_or(0.0);
            format!("notes={}, median_hz={med:.2}", notes.len())
        }
        "plucked_guitar_decay_and_fifth_overlap" => {
            let single_string = notes.iter().all(|n| n.string_id.unwrap_or(0) == 0);
            let hop = (0.040 * f64::from(rate)).round() as usize;
            let i_lo = (0.12 * f64::from(rate)).round() as usize;
            let i_hi = (1.35 * f64::from(rate)).round() as usize;
            let r = pearson_r(
                &rms_envelope(orig, i_lo, i_hi, hop),
                &rms_envelope(dry, i_lo, i_hi, hop),
            );
            if !single_string {
                failures.push("Single plucked string spawned extra string_id".into());
            }
            if !r.is_finite() || r < 0.90 {
                failures.push(format!("Plucked decay envelope correlation {r:.4} < 0.90"));
            }
            format!(
                "single_string={single_string}, env_r={r:.4}, notes={}",
                notes.len()
            )
        }
        "woodwind_breath_flute_and_weak_h1_reed" => {
            let ok = notes.len() == 1
                && note_median_hz(&notes[0]).is_some_and(|hz| cents_error(hz, 330.0).abs() <= 25.0);
            if !ok {
                failures.push(format!(
                    "Weak-H1 reed failed to lock 1 note near 330 Hz (got {} note(s))",
                    notes.len()
                ));
            }
            let med = notes.first().and_then(note_median_hz).unwrap_or(0.0);
            format!("notes={}, median_hz={med:.2}", notes.len())
        }
        "brass_quiet_pp_46hz_tuba" => {
            let ok = notes.len() == 1
                && note_median_hz(&notes[0])
                    .is_some_and(|hz| cents_error(hz, 46.2493).abs() <= 15.0)
                && (notes[0].start - 0.08).abs() <= 0.045;
            if !ok {
                failures.push(format!(
                    "Quiet pp F#1 tuba (46.25 Hz) check failed (notes={})",
                    notes.len()
                ));
            }
            let med = notes.first().and_then(note_median_hz).unwrap_or(0.0);
            let start = notes.first().map(|n| n.start).unwrap_or(0.0);
            format!(
                "notes={}, median_hz={med:.2}, onset_s={start:.3}",
                notes.len()
            )
        }
        "keyboard_piano_c2_and_e4_major_triad" => {
            let targets = [329.6276_f64, 415.3047_f64, 493.8833_f64];
            let found_count = targets
                .iter()
                .filter(|&&t| {
                    notes.iter().any(|n| {
                        note_median_hz(n).is_some_and(|hz| cents_error(hz, t).abs() <= 35.0)
                    })
                })
                .count();
            let subharm_ghost = notes
                .iter()
                .any(|n| note_median_hz(n).is_some_and(|hz| hz < 220.0));
            if found_count < 3 {
                failures.push(format!(
                    "Expected all 3 E4 major triad voices, found {found_count}/3"
                ));
            }
            if subharm_ghost {
                failures.push(
                    "Detected virtual subharmonic ghost below 220 Hz on E4 major triad".into(),
                );
            }
            format!(
                "triad_voices={found_count}/3, subharm_ghost={subharm_ghost}, notes={}",
                notes.len()
            )
        }
        "solo_voice_formant_h2_over_h1" => {
            let f0 = 535.0_f64;
            let Some(frames) = voice_frames else {
                failures.push("SoloVoice analysis produced no voice_track".into());
                return (failures, "voice_track=None".into());
            };
            let active: Vec<_> = frames
                .iter()
                .filter(|f| (0.18..0.87).contains(&f.time_s) && f.is_voiced)
                .collect();
            let bad_pitch = active
                .iter()
                .filter(|f| {
                    f.f0_hz
                        .is_none_or(|hz| cents_error(f64::from(hz), f0).abs() > 35.0)
                })
                .count();
            let tail_voiced = frames
                .iter()
                .filter(|f| f.time_s >= 1.14 && f.is_voiced)
                .count();
            if active.len() < 60 {
                failures.push(format!(
                    "Expected >=60 voiced soprano frames, got {}",
                    active.len()
                ));
            }
            if bad_pitch > 0 {
                failures.push(format!(
                    "{bad_pitch} voiced soprano frames deviated >35c from 535 Hz"
                ));
            }
            if tail_voiced > 0 {
                failures.push(format!(
                    "Ultra-quiet trailing burst stayed voiced ({tail_voiced} frames)"
                ));
            }
            format!(
                "voiced_active={}, bad_pitch={bad_pitch}, tail_voiced={tail_voiced}",
                active.len()
            )
        }
        other => {
            failures.push(format!("No accuracy verifier defined for probe '{other}'"));
            "unverified".into()
        }
    };
    (failures, summary)
}
