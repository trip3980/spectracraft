// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Built-in deterministic synthetic engineering controls (never substitute for real recordings)
//! and source catalog lookup helpers.

use std::f64::consts::TAU;
use vc_instruments::studio_catalog::SourceEntry;

pub(crate) fn find_catalog_source<'a>(
    sources: &'a [SourceEntry],
    id: &str,
) -> Option<(usize, &'a SourceEntry)> {
    sources.iter().enumerate().find(|(_, s)| s.id == id)
}

/// Deterministic built-in synthetic engineering controls (never substitute for real recordings).
pub(crate) fn synthesize_builtin_control(
    asset_id: &str,
    sample_rate: u32,
    frame_count: usize,
) -> Option<Vec<f32>> {
    if !(8_000..=384_000).contains(&sample_rate) || frame_count == 0 || frame_count > 16_000_000 {
        return None;
    }
    let fs = f64::from(sample_rate);
    match asset_id {
        "builtin:ctrl_guitar_plucked_arpeggio" => {
            let notes: [(f64, f64, f64); 4] = [
                (0.15, 0.65, 196.0),
                (0.70, 1.20, 246.94),
                (1.25, 1.75, 293.66),
                (1.80, 2.40, 392.0),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset;
                    let lt = offset as f64 / fs;
                    let attack = (lt / 0.008).min(1.0);
                    let decay = (-lt / 0.35).exp();
                    let rel = if i + 480 > end {
                        (end - i) as f64 / 480.0
                    } else {
                        1.0
                    };
                    let val = 0.28
                        * attack
                        * decay
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.48 * (TAU * 2.0 * hz * lt).sin()
                            + 0.22 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_bass_low_register" => {
            let notes: [(f64, f64, f64); 2] = [(0.15, 0.90, 41.20), (1.00, 1.75, 55.0)];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let lt = offset as f64 / fs;
                    let env = (lt / 0.012).min(1.0) * (-lt / 0.55).exp();
                    let val =
                        0.35 * env * ((TAU * hz * lt).sin() + 0.35 * (TAU * 2.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_vocal_sustained_vowel" => {
            let notes: [(f64, f64, f64); 2] = [(0.15, 0.95, 440.0), (1.05, 1.85, 523.25)];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset;
                    let lt = offset as f64 / fs;
                    let attack = (lt / 0.03).min(1.0);
                    let rel = if i + 960 > end {
                        (end - i) as f64 / 960.0
                    } else {
                        1.0
                    };
                    let val = 0.28
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.42 * (TAU * 2.0 * hz * lt).sin()
                            + 0.18 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_unpitched_percussion_clicks" => {
            let onsets = [0.20_f64, 0.70, 1.20];
            let mut out = vec![0.0_f32; frame_count];
            let mut rng = 0x517c_c1b7_2722_0a95_u64;
            for onset in onsets {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let len = (0.08 * fs).round() as usize;
                let end = start.saturating_add(len).min(frame_count);
                for (offset, sample) in out[start..end].iter_mut().enumerate() {
                    let lt = offset as f64 / fs;
                    rng = rng
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    let u = ((rng >> 32) as f64 / (u32::MAX as f64)) * 2.0 - 1.0;
                    *sample += (0.45 * (-lt / 0.015).exp() * u) as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_true_silence" => Some(vec![0.0_f32; frame_count]),
        "builtin:ctrl_guitar_semitone_legato" => {
            // Contiguous 1-semitone legato fretted phrase (E4 -> F4 -> F#4 -> G4) with no silent gaps
            let notes: [(f64, f64, f64); 4] = [
                (0.15, 0.55, 329.63),
                (0.55, 0.95, 349.23),
                (0.95, 1.35, 369.99),
                (1.35, 1.85, 392.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            let mut phase = 0.0_f64;
            for (i, slot) in out.iter_mut().enumerate() {
                let t = i as f64 / fs;
                if let Some(&(onset, offset, hz)) =
                    notes.iter().find(|&&(on, off, _)| t >= on && t < off)
                {
                    let lt = t - onset;
                    let rem = offset - t;
                    let attack = if (onset - 0.15).abs() < 1e-6 {
                        (lt / 0.008).min(1.0)
                    } else {
                        0.82 + 0.18 * (lt / 0.010).min(1.0)
                    };
                    let decay = (-lt / 0.45).exp();
                    let rel = if (offset - 1.85).abs() < 1e-6 && rem < 0.015 {
                        (rem / 0.015).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    phase += TAU * hz / fs;
                    let val = 0.27
                        * attack
                        * decay
                        * rel
                        * (phase.sin()
                            + 0.46 * (2.0 * phase).sin()
                            + 0.24 * (3.0 * phase).sin()
                            + 0.12 * (4.0 * phase).sin());
                    *slot = val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_bowed_cello_sustained" => {
            // Open-string bowed cello phrase (G2 98.00 Hz, D3 146.83 Hz, A3 220.00 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.80, 98.00),
                (0.90, 1.55, 146.83),
                (1.65, 2.30, 220.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.035).min(1.0);
                    let rel = if i + 1200 > end {
                        (end - i) as f64 / 1200.0
                    } else {
                        1.0
                    };
                    let val = 0.26
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.52 * (TAU * 2.0 * hz * lt).sin()
                            + 0.31 * (TAU * 3.0 * hz * lt).sin()
                            + 0.18 * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_woodwind_flute_sustained" => {
            // Concert flute sustained phrase (C5 523.25 Hz, D5 587.33 Hz, E5 659.25 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.75, 523.25),
                (0.85, 1.45, 587.33),
                (1.55, 2.15, 659.25),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.025).min(1.0);
                    let rel = if i + 960 > end {
                        (end - i) as f64 / 960.0
                    } else {
                        1.0
                    };
                    let val = 0.27
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.28 * (TAU * 2.0 * hz * lt).sin()
                            + 0.11 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_brass_tuba_low_register" => {
            // Low brass sustained phrase (D1 36.71 Hz, F1 43.65 Hz, Bb1 58.27 Hz) below 75 Hz guitar floor
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.85, 36.71),
                (0.95, 1.65, 43.65),
                (1.75, 2.45, 58.27),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.030).min(1.0);
                    let rel = if i + 1200 > end {
                        (end - i) as f64 / 1200.0
                    } else {
                        1.0
                    };
                    let val = 0.30
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.55 * (TAU * 2.0 * hz * lt).sin()
                            + 0.32 * (TAU * 3.0 * hz * lt).sin()
                            + 0.16 * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_woodwind_piccolo_high_register" => {
            // High woodwind sustained phrase (G6 1567.98 Hz, C7 2093.00 Hz, E7 2637.02 Hz) above 1400 Hz guitar ceiling
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.75, 1567.98),
                (0.85, 1.45, 2093.00),
                (1.55, 2.15, 2637.02),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.015).min(1.0);
                    let rel = if i + 720 > end {
                        (end - i) as f64 / 720.0
                    } else {
                        1.0
                    };
                    let val = 0.27
                        * attack
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.24 * (TAU * 2.0 * hz * lt).sin()
                            + 0.09 * (TAU * 3.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        "builtin:ctrl_percussion_vibraphone_pitched" => {
            // Tuned mallet percussion strikes (C4 261.63 Hz, E4 329.63 Hz, G4 392.00 Hz)
            let notes: [(f64, f64, f64); 3] = [
                (0.15, 0.80, 261.63),
                (0.90, 1.55, 329.63),
                (1.65, 2.30, 392.00),
            ];
            let mut out = vec![0.0_f32; frame_count];
            for (onset, offset, hz) in notes {
                let start = ((onset * fs).round() as usize).min(frame_count);
                let end = ((offset * fs).round() as usize).clamp(start, frame_count);
                for (offset_idx, sample) in out[start..end].iter_mut().enumerate() {
                    let i = start + offset_idx;
                    let lt = offset_idx as f64 / fs;
                    let attack = (lt / 0.004).min(1.0);
                    let decay = (-lt / 0.55).exp();
                    let rel = if i + 720 > end {
                        (end - i) as f64 / 720.0
                    } else {
                        1.0
                    };
                    // Vibraphone bar fundamental + 4f tuned overtone
                    let val = 0.30
                        * attack
                        * decay
                        * rel
                        * ((TAU * hz * lt).sin()
                            + 0.28 * (-lt / 0.18).exp() * (TAU * 4.0 * hz * lt).sin());
                    *sample += val as f32;
                }
            }
            Some(out)
        }
        _ => None,
    }
}
