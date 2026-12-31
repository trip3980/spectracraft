// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Causal Decaying Physical Resonance vs. Polyphonic False-Excitation Classifier (`<= 24 KiB`).

use super::{
    cents_diff, compute_audio_pitch_frames_for_capability, ExpectedEvent, SourceAnalysisCapability,
};
use crate::source_qualification::ResonanceExcitationReport;

/// Evaluates post-offset voicing across both monophonic and all polyphonic `dry_multi_frames`
/// voices so spurious upper polyphonic pitches cannot hide behind a decaying lower resonance voice.
pub fn evaluate_resonance_vs_false_excitation(
    pitched_expected: &[&ExpectedEvent],
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
    dry_mono_frames: &[(f64, Option<f64>)],
    dry_multi_frames: &[(f64, Vec<f64>)],
) -> ResonanceExcitationReport {
    let rms_at = |buf: &[f32], t_s: f64| -> f64 {
        if rate == 0 || rate > 384_000 || buf.is_empty() || !t_s.is_finite() {
            return 0.0;
        }
        let half = ((rate as usize) / 50).max(1);
        let center = ((t_s.max(0.0) * f64::from(rate)).round() as usize).min(buf.len() - 1);
        let lo = center.saturating_sub(half);
        let hi = (center + half).min(buf.len());
        if hi <= lo {
            return 0.0;
        }
        let rms = (buf[lo..hi]
            .iter()
            .map(|&s| {
                let x = if s.is_finite() { f64::from(s) } else { 0.0 };
                x * x
            })
            .sum::<f64>()
            / (hi - lo) as f64)
            .sqrt();
        if rms.is_finite() {
            rms
        } else {
            0.0
        }
    };
    let valid_hz = |opt: Option<f64>| opt.filter(|hz| hz.is_finite() && *hz > 0.0);

    const REF_SILENCE_RMS: f64 = 2.0e-3;
    let mut outside_total = 0usize;
    let mut total_voiced = 0usize;
    let mut resonance_frames = 0usize;
    let mut false_exc_frames = 0usize;
    let mut unprompted_attack = 0usize;
    let mut spurious_pitch = 0usize;
    let mut silent_hallucination = 0usize;

    if !pitched_expected.is_empty() {
        let mut min_dry_rms_since_offset = vec![f64::INFINITY; pitched_expected.len()];
        let mut mp_cursor = 0usize;
        for &(t, mono_opt) in dry_mono_frames {
            if !t.is_finite() {
                continue;
            }
            while mp_cursor + 1 < dry_multi_frames.len()
                && (!dry_multi_frames[mp_cursor].0.is_finite()
                    || (dry_multi_frames[mp_cursor + 1].0.is_finite()
                        && (dry_multi_frames[mp_cursor + 1].0 - t).abs()
                            <= (dry_multi_frames[mp_cursor].0 - t).abs()))
            {
                mp_cursor += 1;
            }
            let d_rms = rms_at(dry, t);
            for (ei, exp) in pitched_expected.iter().enumerate() {
                if exp.offset_s.is_finite() && t >= exp.offset_s && t <= exp.offset_s + 1.50 {
                    min_dry_rms_since_offset[ei] = min_dry_rms_since_offset[ei].min(d_rms);
                }
            }

            let inside_nominal = pitched_expected.iter().any(|e| {
                e.onset_s.is_finite()
                    && e.offset_s.is_finite()
                    && t >= (e.onset_s - 0.030).max(0.0)
                    && t <= e.offset_s + 0.065
            });
            if inside_nominal {
                continue;
            }
            outside_total += 1;

            let mut candidate_pitches: Vec<f64> = Vec::with_capacity(5);
            if let Some(mhz) = valid_hz(mono_opt) {
                candidate_pitches.push(mhz);
            }
            if let Some(&(mt, ref voices)) = dry_multi_frames.get(mp_cursor) {
                if mt.is_finite() && (mt - t).abs() <= 0.008 {
                    for &vhz in voices {
                        if vhz.is_finite()
                            && vhz > 0.0
                            && !candidate_pitches
                                .iter()
                                .any(|&ex| cents_diff(ex, vhz) <= 25.0)
                        {
                            candidate_pitches.push(vhz);
                        }
                    }
                }
            }

            if candidate_pitches.is_empty() {
                continue;
            }
            total_voiced += 1;

            let r_rms = rms_at(reference, t);
            if r_rms < REF_SILENCE_RMS {
                false_exc_frames += 1;
                silent_hallucination += 1;
                continue;
            }

            let mut all_voices_causal = true;
            let mut any_reattack = false;
            let mut any_spurious = false;

            for hz in candidate_pitches {
                let mut voice_causal = false;
                let mut voice_reattacked = false;
                for (ei, exp) in pitched_expected.iter().enumerate() {
                    let Some(exp_hz) = exp.hz.filter(|h| h.is_finite() && *h > 0.0) else {
                        continue;
                    };
                    if exp.offset_s.is_finite() && t > exp.offset_s && t <= exp.offset_s + 1.50 {
                        let pitch_matches =
                            cents_diff(hz, exp_hz) <= 60.0 || cents_diff(hz, exp_hz * 2.0) <= 55.0;
                        if pitch_matches {
                            let min_seen = min_dry_rms_since_offset[ei];
                            if d_rms <= min_seen * 1.38 + 1.5e-3 {
                                voice_causal = true;
                                break;
                            } else {
                                voice_reattacked = true;
                            }
                        }
                    }
                }
                if !voice_causal {
                    all_voices_causal = false;
                    if voice_reattacked {
                        any_reattack = true;
                    } else {
                        any_spurious = true;
                    }
                }
            }

            if all_voices_causal {
                resonance_frames += 1;
            } else {
                false_exc_frames += 1;
                if any_spurious {
                    spurious_pitch += 1;
                } else if any_reattack {
                    unprompted_attack += 1;
                }
            }
        }
        return ResonanceExcitationReport {
            evaluation_basis: "external_annotation_post_offset_vs_false_excitation".to_string(),
            outside_nominal_frames: outside_total,
            total_outside_voiced_frames: total_voiced,
            total_outside_voiced_rate: if outside_total > 0 {
                Some(total_voiced as f64 / outside_total as f64)
            } else {
                None
            },
            physical_resonance_frames: resonance_frames,
            physical_resonance_rate: if outside_total > 0 {
                Some(resonance_frames as f64 / outside_total as f64)
            } else {
                None
            },
            false_excitation_frames: false_exc_frames,
            false_excitation_rate: if outside_total > 0 {
                Some(false_exc_frames as f64 / outside_total as f64)
            } else {
                None
            },
            unprompted_attack_frames: unprompted_attack,
            spurious_pitch_frames: spurious_pitch,
            silent_hallucination_frames: silent_hallucination,
        };
    }

    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let len = ref_frames.len().min(dry_mono_frames.len());
    let mut last_ref_voiced: Option<(f64, f64, f64)> = None;
    for i in 0..len {
        let (t, r_opt) = ref_frames[i];
        if !t.is_finite() {
            continue;
        }
        let d_opt = valid_hz(dry_mono_frames[i].1);
        let d_rms = rms_at(dry, t);
        if let Some(r_hz) = valid_hz(r_opt) {
            last_ref_voiced = Some((t, r_hz, d_rms));
            continue;
        }
        if let Some((_, _, ref mut min_r)) = last_ref_voiced {
            *min_r = (*min_r).min(d_rms);
        }
        outside_total += 1;
        let Some(d_hz) = d_opt else {
            continue;
        };
        total_voiced += 1;
        let r_rms = rms_at(reference, t);
        if r_rms < REF_SILENCE_RMS {
            false_exc_frames += 1;
            silent_hallucination += 1;
            continue;
        }
        if let Some((last_t, last_hz, min_r)) = last_ref_voiced {
            if t - last_t <= 0.35
                && cents_diff(d_hz, last_hz) <= 60.0
                && d_rms <= min_r * 1.38 + 1.5e-3
            {
                resonance_frames += 1;
            } else {
                false_exc_frames += 1;
                if cents_diff(d_hz, last_hz) <= 60.0 {
                    unprompted_attack += 1;
                } else {
                    spurious_pitch += 1;
                }
            }
        } else {
            false_exc_frames += 1;
            spurious_pitch += 1;
        }
    }

    ResonanceExcitationReport {
        evaluation_basis: "acoustic_reference_unvoiced_vs_dry_decay_and_excitation".to_string(),
        outside_nominal_frames: outside_total,
        total_outside_voiced_frames: total_voiced,
        total_outside_voiced_rate: if outside_total > 0 {
            Some(total_voiced as f64 / outside_total as f64)
        } else {
            None
        },
        physical_resonance_frames: resonance_frames,
        physical_resonance_rate: if outside_total > 0 {
            Some(resonance_frames as f64 / outside_total as f64)
        } else {
            None
        },
        false_excitation_frames: false_exc_frames,
        false_excitation_rate: if outside_total > 0 {
            Some(false_exc_frames as f64 / outside_total as f64)
        } else {
            None
        },
        unprompted_attack_frames: unprompted_attack,
        spurious_pitch_frames: spurious_pitch,
        silent_hallucination_frames: silent_hallucination,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resonance_evaluator_filters_non_finite_timestamps_invalid_f0_and_zero_rate() {
        let exp = ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.05,
            offset_s: 0.25,
            hz: Some(220.0),
        };
        let exp_slice = [&exp];
        let mono_frames = [
            (f64::NAN, Some(440.0)),
            (0.40, Some(f64::NAN)),
            (0.45, Some(-110.0)),
        ];
        let multi_frames = [
            (f64::INFINITY, vec![220.0]),
            (0.40, vec![f64::NAN, 0.0]),
            (0.45, vec![-55.0]),
        ];
        let rep = evaluate_resonance_vs_false_excitation(
            &exp_slice,
            &[0.0_f32; 16],
            &[0.0_f32; 16],
            0,
            SourceAnalysisCapability::GuitarPitched,
            &mono_frames,
            &multi_frames,
        );
        assert_eq!(rep.outside_nominal_frames, 2);
        assert_eq!(rep.total_outside_voiced_frames, 0);
        assert_eq!(rep.false_excitation_frames, 0);

        let unannotated_mono = [(0.03, Some(f64::NAN)), (0.04, Some(-220.0))].repeat(8);
        let rep_fallback = evaluate_resonance_vs_false_excitation(
            &[],
            &[0.0_f32; 65_536],
            &[0.0_f32; 65_536],
            384_000,
            SourceAnalysisCapability::GuitarPitched,
            &unannotated_mono,
            &[],
        );
        assert_eq!(rep_fallback.total_outside_voiced_frames, 0);
        assert_eq!(rep_fallback.false_excitation_frames, 0);
    }
}
