// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Independent Rust audio scorers for recorded-source qualification:
//! - Capability-bounded monophonic YIN CMNDF (`v1.0.0` & `v1.1.0`)
//! - Iterative harmonic-salience multi-pitch (`K <= 4`, zero octave folding, `v2.0.0`)
//! - Explicit frame-level pitch-coverage decomposition (`v2.1.0`)
//! - Reference-vs-dry pitch/velocity/envelope contour comparator
//! - Causal decaying physical resonance vs false excitation classifier
//! - Unpitched transient onset detector and TSV/JSON mismatch formatter

use super::types::{
    CaseMismatchTable, ContinuousVoicedPitchCriteria, ContourEvaluationReport, ExpectedEvent,
    MultiPitchEvaluationReport, NoteMismatchEntry, PitchCoverageReport, PitchedNoteCriteria,
    ResonanceExcitationReport, ScorerVersion, UnmatchedDetectedEntry, UnpitchedHitCriteria,
};
use crate::dsp;
use rustfft::{num_complex::Complex, FftPlanner};
use sc_reperform::reperform::SourceAnalysisCapability;

pub(crate) fn cents_diff(a_hz: f64, b_hz: f64) -> f64 {
    if a_hz <= 0.0 || b_hz <= 0.0 {
        return f64::INFINITY;
    }
    1200.0 * (a_hz / b_hz).log2().abs()
}

/// Independent YIN-style CMNDF frame pitch estimator operating strictly on rendered audio.
/// Performs no octave folding, no pitch correction, and no DTW.
#[cfg(test)]
#[allow(dead_code)]
fn estimate_audio_frame_f0_hz_with_guard(
    frame: &[f32],
    rate: u32,
    min_hz: f64,
    max_hz: f64,
    require_first_half_rms: bool,
) -> Option<f64> {
    let n = frame.len();
    let half = n / 2;
    if n < 64 || half < 32 || rate == 0 {
        return None;
    }
    let rms = (frame
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / n as f64)
        .sqrt();
    if rms < 5e-3 {
        return None;
    }
    if require_first_half_rms {
        // YIN integrates diff[tau] over `frame[..half]`. If `frame[..half]` is pre-onset silence while
        // a note enters in `frame[half..n]`, `diff[1..k]` is identically 0.0 and would hallucinate
        // high-frequency pitch before physical note onset. Require active energy in the reference half.
        let rms_half = (frame[..half]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / half as f64)
            .sqrt();
        if rms_half < 5e-3 {
            return None;
        }
    }

    let fs = f64::from(rate);
    let min_lag = ((fs / max_hz).floor() as usize).max(2);
    let max_lag = ((fs / min_hz).ceil() as usize).min(half.saturating_sub(1));
    if min_lag >= max_lag {
        return None;
    }

    let mut diff = vec![0.0_f64; max_lag + 1];
    for tau in 1..=max_lag {
        let mut sum = 0.0_f64;
        for i in 0..half {
            let d = f64::from(frame[i]) - f64::from(frame[i + tau]);
            sum += d * d;
        }
        diff[tau] = sum;
    }

    let mut cmndf = vec![1.0_f64; max_lag + 1];
    let mut running = 0.0_f64;
    for tau in 1..=max_lag {
        running += diff[tau];
        cmndf[tau] = if running > 1e-18 {
            diff[tau] * (tau as f64) / running
        } else {
            1.0
        };
    }

    let threshold = 0.22;
    let mut best_tau: Option<usize> = None;
    let mut tau = min_lag;
    while tau <= max_lag {
        if cmndf[tau] < threshold {
            while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                tau += 1;
            }
            best_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    let tau0 = best_tau?;
    let refined = if tau0 > min_lag && tau0 < max_lag {
        let y0 = cmndf[tau0 - 1];
        let y1 = cmndf[tau0];
        let y2 = cmndf[tau0 + 1];
        let denom = y0 - 2.0 * y1 + y2;
        if denom.abs() > 1e-12 {
            (tau0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            tau0 as f64
        }
    } else {
        tau0 as f64
    };
    if refined <= 0.0 {
        return None;
    }
    Some(fs / refined)
}

#[derive(Clone, Debug)]
pub(crate) struct DetectedAudioNote {
    pub(crate) start_s: f64,
    pub(crate) end_s: f64,
    pub(crate) median_hz: f64,
}

fn capability_scorer_window_and_bounds(source_cap: SourceAnalysisCapability) -> (usize, f64, f64) {
    match source_cap.f0_bounds_hz() {
        Some((floor, ceil)) => {
            let need_deep_win = floor < 35.0;
            let win_ms = if need_deep_win { 85 } else { 60 };
            let min_hz = if need_deep_win { 26.0 } else { 32.0 };
            let max_hz = if ceil > 2000.0 { 4300.0 } else { 2000.0 };
            (win_ms, min_hz, max_hz)
        }
        None => (60, 32.0, 2000.0),
    }
}

pub fn compute_audio_pitch_frames_with_bounds(
    dry: &[f32],
    rate: u32,
    win_ms: usize,
    min_hz: f64,
    max_hz: f64,
    require_first_half_rms: bool,
) -> Vec<(f64, Option<f64>)> {
    if rate == 0 || !min_hz.is_finite() || !max_hz.is_finite() || min_hz <= 0.0 || max_hz <= min_hz
    {
        return Vec::new();
    }
    let hop = ((rate as usize) / 100).max(1); // 10 ms hop
    let win = ((rate as usize).saturating_mul(win_ms) / 1000).max(256);
    let half = win / 2;
    if dry.len() < win || win < 64 || half < 32 {
        return Vec::new();
    }
    let fs = f64::from(rate);
    let min_lag = ((fs / max_hz).floor() as usize).max(2);
    let max_lag = ((fs / min_hz).ceil() as usize).min(half.saturating_sub(1));
    if min_lag >= max_lag {
        return dry
            .windows(win)
            .step_by(hop)
            .enumerate()
            .map(|(k, _)| ((k * hop + half) as f64 / fs, None))
            .collect();
    }

    // Exact algebraic YIN difference function via f64 FFT linear cross-correlation:
    // For a[0..half] = frame[0..half] (zero-padded to N >= win) and b[0..win] = frame[0..win],
    // circular correlation R[tau] = (1/N) * IFFT(conj(FFT(a)) * FFT(b))[tau] equals
    // sum_{i=0..half-1} frame[i] * frame[i + tau] with zero wraparound for all 0 <= tau <= half.
    let Some(nfft) = win.checked_next_power_of_two() else {
        return Vec::new();
    };
    let inv_nfft = 1.0 / (nfft as f64);
    let mut planner = FftPlanner::<f64>::new();
    let fft_fwd = planner.plan_fft_forward(nfft);
    let fft_inv = planner.plan_fft_inverse(nfft);
    let scratch_len = fft_fwd
        .get_inplace_scratch_len()
        .max(fft_inv.get_inplace_scratch_len());
    let mut fft_a = vec![Complex::new(0.0, 0.0); nfft];
    let mut fft_b = vec![Complex::new(0.0, 0.0); nfft];
    let mut scratch = vec![Complex::new(0.0, 0.0); scratch_len];
    let mut ps = vec![0.0_f64; win + 1];
    let mut diff = vec![0.0_f64; max_lag + 1];
    let mut cmndf = vec![1.0_f64; max_lag + 1];

    let mut frames = Vec::with_capacity((dry.len() - win) / hop + 1);
    let mut pos = 0usize;
    while pos + win <= dry.len() {
        let center_s = (pos + half) as f64 / fs;
        let frame = &dry[pos..pos + win];
        ps[0] = 0.0;
        for (i, &s) in frame.iter().enumerate() {
            let x = if s.is_finite() { f64::from(s) } else { 0.0 };
            ps[i + 1] = ps[i] + x * x;
        }
        let rms = (ps[win] / win as f64).sqrt();
        let rms_half = (ps[half] / half as f64).sqrt();
        if !rms.is_finite()
            || !rms_half.is_finite()
            || rms < 5e-3
            || (require_first_half_rms && rms_half < 5e-3)
        {
            frames.push((center_s, None));
            pos += hop;
            continue;
        }

        for i in 0..half {
            let x = if frame[i].is_finite() {
                f64::from(frame[i])
            } else {
                0.0
            };
            fft_a[i] = Complex::new(x, 0.0);
            fft_b[i] = Complex::new(x, 0.0);
        }
        for i in half..win {
            let x = if frame[i].is_finite() {
                f64::from(frame[i])
            } else {
                0.0
            };
            fft_a[i] = Complex::new(0.0, 0.0);
            fft_b[i] = Complex::new(x, 0.0);
        }
        fft_a[win..].fill(Complex::new(0.0, 0.0));
        fft_b[win..].fill(Complex::new(0.0, 0.0));

        fft_fwd.process_with_scratch(&mut fft_a, &mut scratch);
        fft_fwd.process_with_scratch(&mut fft_b, &mut scratch);
        for k in 0..nfft {
            fft_b[k] = fft_a[k].conj() * fft_b[k];
        }
        fft_inv.process_with_scratch(&mut fft_b, &mut scratch);

        let e0 = ps[half];
        cmndf[0] = 1.0;
        let mut running = 0.0_f64;
        for tau in 1..=max_lag {
            let e_tau = ps[tau + half] - ps[tau];
            let r_tau = fft_b[tau].re * inv_nfft;
            let d = (e0 + e_tau - 2.0 * r_tau).max(0.0);
            diff[tau] = d;
            running += d;
            cmndf[tau] = if running > 1e-18 {
                d * (tau as f64) / running
            } else {
                1.0
            };
        }

        let threshold = 0.22;
        let mut best_tau: Option<usize> = None;
        let mut tau = min_lag;
        while tau <= max_lag {
            if cmndf[tau] < threshold {
                while tau < max_lag && cmndf[tau + 1] < cmndf[tau] {
                    tau += 1;
                }
                best_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        let f0 = best_tau.and_then(|tau0| {
            let refined = if tau0 > min_lag && tau0 < max_lag {
                let y0 = cmndf[tau0 - 1];
                let y1 = cmndf[tau0];
                let y2 = cmndf[tau0 + 1];
                let denom = y0 - 2.0 * y1 + y2;
                if denom.abs() > 1e-12 {
                    (tau0 as f64) + (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    tau0 as f64
                }
            } else {
                tau0 as f64
            };
            (refined > 0.0).then_some(fs / refined)
        });

        frames.push((center_s, f0));
        pos += hop;
    }
    frames
}

pub fn compute_audio_pitch_frames(dry: &[f32], rate: u32) -> Vec<(f64, Option<f64>)> {
    compute_audio_pitch_frames_with_bounds(dry, rate, 60, 32.0, 2000.0, true)
}

/// Independent capability-aware YIN frame pitch stream on rendered `dry` audio under a specific
/// [`ScorerVersion`], allowing identical-scorer evaluation across `checkpoint5`, `checkpoint6`, and `checkpoint7`.
pub(crate) fn compute_audio_pitch_frames_for_scorer(
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
    version: ScorerVersion,
) -> Vec<(f64, Option<f64>)> {
    match version {
        ScorerVersion::V1_0Checkpoint5Mono => {
            compute_audio_pitch_frames_with_bounds(dry, rate, 60, 32.0, 2000.0, false)
        }
        ScorerVersion::V1_1Checkpoint6Mono
        | ScorerVersion::V2_0MultiPitchAndContour
        | ScorerVersion::V2_1PitchCoverage => {
            let (win_ms, min_hz, max_hz) = capability_scorer_window_and_bounds(source_cap);
            compute_audio_pitch_frames_with_bounds(dry, rate, win_ms, min_hz, max_hz, true)
        }
    }
}

pub(crate) fn compute_audio_pitch_frames_for_capability(
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
) -> Vec<(f64, Option<f64>)> {
    compute_audio_pitch_frames_for_scorer(dry, rate, source_cap, ScorerVersion::V1_1Checkpoint6Mono)
}

/// Segment independent monophonic pitched events directly from rendered dry audio (no cue trust).
///
/// Scope limitation: this detector tracks a single dominant F0 per frame via YIN CMNDF and
/// segments non-overlapping monophonic note plateaus (splitting on >= 20 ms unvoiced gaps or
/// sustained > 80-cent pitch steps so 1-semitone 100-cent legato transitions separate cleanly).
/// Simultaneous polyphonic chords/dyads are NOT multi-pitch decomposed here.
pub(crate) fn detect_audio_pitched_events(frames: &[(f64, Option<f64>)]) -> Vec<DetectedAudioNote> {
    let mut events = Vec::new();
    let mut cur_start: Option<f64> = None;
    let mut cur_end = 0.0_f64;
    let mut cur_hz: Vec<f64> = Vec::new();
    let mut gap_frames = 0usize;

    let flush = |events: &mut Vec<DetectedAudioNote>,
                 start: &mut Option<f64>,
                 end: f64,
                 hzs: &mut Vec<f64>| {
        if let Some(s) = start.take() {
            if hzs.len() >= 3 && (end - s) >= 0.03 {
                hzs.sort_by(|a, b| a.total_cmp(b));
                let med = hzs[hzs.len() / 2];
                events.push(DetectedAudioNote {
                    start_s: s,
                    end_s: end,
                    median_hz: med,
                });
            }
            hzs.clear();
        }
    };

    for (idx, &(t, f0_opt)) in frames.iter().enumerate() {
        match f0_opt {
            Some(hz) => {
                if cur_start.is_some() && !cur_hz.is_empty() {
                    let mut tmp = cur_hz.clone();
                    tmp.sort_by(|a, b| a.total_cmp(b));
                    let med = tmp[tmp.len() / 2];
                    let step = cents_diff(hz, med);
                    let sustained_semitone_step = step > 80.0
                        && frames
                            .get(idx + 1)
                            .and_then(|&(_, next_opt)| next_opt)
                            .is_some_and(|next_hz| {
                                cents_diff(next_hz, med) > 80.0 && cents_diff(next_hz, hz) <= 45.0
                            });
                    if step > 120.0 || sustained_semitone_step {
                        flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
                    }
                }
                if cur_start.is_none() {
                    // Center of 60ms window is ~25-30ms after physical onset; step back 20ms for onset estimate
                    cur_start = Some((t - 0.020).max(0.0));
                }
                cur_end = t + 0.020;
                cur_hz.push(hz);
                gap_frames = 0;
            }
            None => {
                if cur_start.is_some() {
                    gap_frames += 1;
                    if gap_frames >= 2 {
                        flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
                        gap_frames = 0;
                    }
                }
            }
        }
    }
    flush(&mut events, &mut cur_start, cur_end, &mut cur_hz);
    events
}

/// Independent one-to-one monophonic pitched event matcher operating on generated `dry_a` audio
/// (no octave folding, no DTW, no cue-only shortcut). Simultaneous chordal/polyphonic notes
/// are not multi-pitch evaluated; simultaneous expected notes cannot both match a single
/// monophonic frame stream and will report reduced recall until polyphonic scoring exists.
pub(crate) fn score_pitched_events_from_audio(
    expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
    criteria: &PitchedNoteCriteria,
) -> (f64, f64, f64, f64) {
    let detected = detect_audio_pitched_events(frames);
    if expected.is_empty() && detected.is_empty() {
        return (1.0, 1.0, 1.0, 1.0);
    }
    if expected.is_empty() {
        return (0.0, 1.0, 0.0, 1.0);
    }
    if detected.is_empty() {
        return (1.0, 0.0, 1.0, 0.0);
    }

    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used_cand = vec![false; detected.len()];
    let mut matched_onset = 0usize;
    let mut matched_offset = 0usize;

    for exp in expected {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let mut best: Option<(usize, f64)> = None;
        for (idx, note) in detected.iter().enumerate() {
            if used_cand[idx] {
                continue;
            }
            let onset_err = (note.start_s - exp.onset_s).abs();
            if onset_err > onset_tol_s {
                continue;
            }
            let cents = cents_diff(note.median_hz, exp_hz);
            if cents <= criteria.pitch_tolerance_cents {
                let cost = onset_err * 1000.0 + cents;
                if best.is_none_or(|(_, c)| cost < c) {
                    best = Some((idx, cost));
                }
            }
        }
        if let Some((idx, _)) = best {
            used_cand[idx] = true;
            matched_onset += 1;
            let dur = (exp.offset_s - exp.onset_s).max(0.0);
            let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
                .max(dur * criteria.offset_tolerance_duration_fraction);
            if (detected[idx].end_s - exp.offset_s).abs() <= off_tol {
                matched_offset += 1;
            }
        }
    }

    let prec = matched_onset as f64 / detected.len() as f64;
    let rec = matched_onset as f64 / expected.len() as f64;
    let off_prec = matched_offset as f64 / detected.len() as f64;
    let off_rec = matched_offset as f64 / expected.len() as f64;
    (prec, rec, off_prec, off_rec)
}

/// Independent continuous voiced-pitch frame accuracy and raw octave-error rate on `dry_a`.
pub(crate) fn score_continuous_voiced_pitch(
    expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
    criteria: &ContinuousVoicedPitchCriteria,
) -> Option<(f64, f64)> {
    let mut total = 0usize;
    let mut accurate = 0usize;
    let mut octave_errors = 0usize;

    for exp in expected {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let dur = (exp.offset_s - exp.onset_s).max(0.0);
        let margin = (dur * 0.12).min(0.035);
        let lo = exp.onset_s + margin;
        let hi = exp.offset_s - margin;
        if hi <= lo {
            continue;
        }
        for &(t, f0_opt) in frames {
            if t < lo || t > hi {
                continue;
            }
            match f0_opt {
                Some(hz) => {
                    total += 1;
                    let cents = cents_diff(hz, exp_hz);
                    if cents <= criteria.pitch_tolerance_cents {
                        accurate += 1;
                    } else if cents_diff(hz, exp_hz * 2.0) <= criteria.pitch_tolerance_cents
                        || cents_diff(hz, exp_hz * 0.5) <= criteria.pitch_tolerance_cents
                    {
                        octave_errors += 1;
                    }
                }
                None => {
                    if criteria.count_unresolved_as_incorrect {
                        total += 1;
                    }
                }
            }
        }
    }
    if total == 0 {
        return None;
    }
    Some((
        accurate as f64 / total as f64,
        octave_errors as f64 / total as f64,
    ))
}

/// Independent false-voicing rate on frames outside all expected pitched intervals
/// (with a 60 ms acoustic decay guard after pitched offsets).
pub(crate) fn score_unvoiced_false_voicing_rate(
    pitched_expected: &[&ExpectedEvent],
    frames: &[(f64, Option<f64>)],
) -> Option<f64> {
    let mut unvoiced_total = 0usize;
    let mut false_voiced = 0usize;
    for &(t, f0_opt) in frames {
        let inside_pitched = pitched_expected
            .iter()
            .any(|e| t >= (e.onset_s - 0.030).max(0.0) && t <= e.offset_s + 0.065);
        if !inside_pitched {
            unvoiced_total += 1;
            if f0_opt.is_some() {
                false_voiced += 1;
            }
        }
    }
    if unvoiced_total == 0 {
        return None;
    }
    Some(false_voiced as f64 / unvoiced_total as f64)
}

const MULTI_PITCH_MAX_POLYPHONY: usize = 4;

/// Independent iterative harmonic-salience multi-pitch frame estimator operating strictly on PCM audio.
/// Extracts up to `MULTI_PITCH_MAX_POLYPHONY` simultaneous fundamentals per 10 ms hop without
/// reading engine cues, performing octave folding, or applying DTW.
pub(crate) fn estimate_multi_pitch_frames(
    audio: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
) -> Vec<(f64, Vec<f64>)> {
    if rate == 0 || audio.is_empty() {
        return Vec::new();
    }
    let (win_ms, min_hz, max_hz) = capability_scorer_window_and_bounds(source_cap);
    let hop = ((rate as usize) / 100).max(1);
    let win = ((rate as usize) * win_ms / 1000).max(256);
    if audio.len() < win {
        return Vec::new();
    }
    let nfft = (win * 4).next_power_of_two().max(8192);
    let fs = f64::from(rate);
    let df = fs / nfft as f64;
    let max_eval_hz = (max_hz * 4.0).clamp(5000.0, 12_000.0).min(fs * 0.45);
    let max_bin = ((max_eval_hz / df).floor() as usize).min(nfft / 2 - 1);
    let hann = dsp::hann(win);
    let win_scale = 2.0 / hann.iter().sum::<f64>().max(1e-9);
    let pad_bins = (nfft / win).max(2);
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut fft_buf = vec![Complex::new(0.0, 0.0); nfft];
    let mut fft_scratch = vec![Complex::new(0.0, 0.0); fft.get_inplace_scratch_len()];
    let mut res_mag = vec![0.0_f64; max_bin + 2];

    let mut f0_grid = Vec::new();
    let mut g_hz = min_hz.max(24.0);
    let step_ratio = 2.0_f64.powf(1.0 / 48.0); // 25 cents
    while g_hz <= max_hz {
        f0_grid.push(g_hz);
        g_hz *= step_ratio;
    }

    let main_lobe_hz = 2.2 * fs / win as f64;
    let mut out = Vec::with_capacity((audio.len() - win) / hop + 1);
    let half = win / 2;
    let mut pos = 0usize;
    while pos + win <= audio.len() {
        let center_s = (pos + half) as f64 / fs;
        let slice = &audio[pos..pos + win];
        let rms = (slice
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / win as f64)
            .sqrt();
        let rms_half = (slice[..half]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / half as f64)
            .sqrt();
        if !rms.is_finite() || rms < 5e-3 || !rms_half.is_finite() || rms_half < 5e-3 {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }

        let mean = slice.iter().map(|&s| f64::from(s)).sum::<f64>() / win as f64;
        for (i, &s) in slice.iter().enumerate() {
            fft_buf[i] = Complex::new((f64::from(s) - mean) * hann[i], 0.0);
        }
        fft_buf[win..].fill(Complex::new(0.0, 0.0));
        fft.process_with_scratch(&mut fft_buf, &mut fft_scratch);

        let mut init_max = 0.0_f64;
        let mut init_power = 0.0_f64;
        for (b, slot) in res_mag.iter_mut().enumerate().take(max_bin + 2) {
            let m = if b == 0 {
                0.0
            } else {
                fft_buf[b].norm() * win_scale
            };
            *slot = m;
            if b >= 1 && b <= max_bin {
                init_max = init_max.max(m);
                init_power += m * m;
            }
        }
        if init_max < 2.5e-3 || init_power < 1e-9 {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }

        // Guard against broadband aperiodic noise: require top spectral peaks to concentrate energy.
        let mut sorted_bins = res_mag[1..=max_bin].to_vec();
        if sorted_bins.is_empty() {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }
        sorted_bins.sort_by(|a, b| b.total_cmp(a));
        let top_bins = (pad_bins * 16).max(16).min(sorted_bins.len());
        let top_power: f64 = sorted_bins[..top_bins].iter().map(|v| v * v).sum();
        let median_bin = sorted_bins[sorted_bins.len() / 2].max(1e-12);
        if top_power / init_power < 0.42 || init_max / median_bin < 6.0 {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }

        // Extract genuine spectral local maxima ONCE on the un-notched Hann spectrum so
        // iterative harmonic subtraction never fabricates cliff peaks at notch boundaries.
        let min_partial = init_max * 0.035;
        let mut peaks: Vec<(f64, f64)> = Vec::new(); // (refined_hz, residual_amp)
        for b in 2..max_bin {
            let m = res_mag[b];
            if m >= min_partial && m > res_mag[b - 1] && m >= res_mag[b + 1] {
                let pk_hz = dsp::refined_bin(&res_mag, b) * df;
                if pk_hz >= min_hz * 0.85 && pk_hz <= max_eval_hz {
                    peaks.push((pk_hz, m));
                }
            }
        }
        if peaks.is_empty() {
            out.push((center_s, Vec::new()));
            pos += hop;
            continue;
        }
        let init_peak_power: f64 = peaks.iter().map(|&(_, a)| a * a).sum::<f64>().max(1e-12);

        let mut selected_f0s: Vec<f64> = Vec::new();
        let mut first_voice_score = 0.0_f64;
        for voice_idx in 0..MULTI_PITCH_MAX_POLYPHONY {
            let res_peak_power: f64 = peaks.iter().map(|&(_, a)| a * a).sum();
            let res_max = peaks.iter().map(|&(_, a)| a).fold(0.0_f64, f64::max);
            if res_peak_power < init_peak_power * 0.04 || res_max < init_max * 0.10 {
                break;
            }

            let mut best_cand: Option<(f64, f64)> = None;
            for &cand_f0 in &f0_grid {
                if selected_f0s
                    .iter()
                    .any(|&prev| cents_diff(cand_f0, prev) < 85.0)
                {
                    continue;
                }
                let collides_overtone = selected_f0s
                    .iter()
                    .any(|&prev| (2..=6).any(|m| cents_diff(cand_f0, prev * m as f64) < 42.0));

                let max_h = ((max_eval_hz / cand_f0).floor() as usize).clamp(1, 8);
                let mut odd_sal = 0.0_f64;
                let mut even_sal = 0.0_f64;
                let mut h1_amp = 0.0_f64;
                let mut h2_amp = 0.0_f64;
                let mut h3_amp = 0.0_f64;
                let mut hits = 0usize;
                let mut ref_num = 0.0_f64;
                let mut ref_den = 0.0_f64;

                for h in 1..=max_h {
                    let target = cand_f0 * h as f64;
                    let mut best_pk: Option<(f64, f64)> = None;
                    for &(pk_hz, pk_amp) in &peaks {
                        if pk_amp < min_partial {
                            continue;
                        }
                        if (pk_hz - target).abs() <= (target * 0.022).max(main_lobe_hz * 0.65)
                            && cents_diff(pk_hz, target) <= 34.0
                            && best_pk.is_none_or(|(_, ba)| pk_amp > ba)
                        {
                            best_pk = Some((pk_hz, pk_amp));
                        }
                    }
                    if let Some((pk_hz, pk_val)) = best_pk {
                        let w = 1.0 / (h as f64).powf(0.52);
                        let sal = pk_val * w;
                        if h == 1 {
                            h1_amp = pk_val;
                        } else if h == 2 {
                            h2_amp = pk_val;
                        } else if h == 3 {
                            h3_amp = pk_val;
                        }
                        if h % 2 == 1 {
                            odd_sal += sal;
                        } else {
                            even_sal += sal;
                        }
                        hits += 1;
                        ref_num += (pk_hz / h as f64) * sal;
                        ref_den += sal;
                    }
                }

                let strong_single_f0 = h1_amp >= res_max * 0.62 && h1_amp >= init_max * 0.14;
                let valid_missing_f0 = voice_idx == 0
                    && h2_amp >= init_max * 0.15
                    && h3_amp >= init_max * 0.12
                    && hits >= 3;
                if hits == 0
                    || (!strong_single_f0 && hits < 2)
                    || (h1_amp < init_max * 0.08 && !valid_missing_f0)
                {
                    continue;
                }
                if voice_idx > 0 && h1_amp < init_max * 0.12 {
                    continue;
                }
                if collides_overtone && (h1_amp < init_max * 0.20 || hits < 2) {
                    continue;
                }

                let raw_sal = odd_sal + even_sal;
                let odd_share = odd_sal / raw_sal.max(1e-12);
                let subharm_guard = if odd_share < 0.16 {
                    0.18
                } else if odd_share < 0.26 {
                    0.62
                } else {
                    1.0
                };

                // Anti-octave-up guard: penalize `cand_f0` if odd half-harmonics (`0.5, 1.5, 2.5 * cand_f0`)
                // carry real unexplained spectral peak energy (meaning true fundamental is `cand_f0 / 2`).
                let mut half_odd_sal = 0.0_f64;
                if cand_f0 * 0.5 >= min_hz {
                    for half_h in [0.5, 1.5, 2.5, 3.5] {
                        let target = cand_f0 * half_h;
                        if target > max_eval_hz {
                            break;
                        }
                        let mut pk = 0.0_f64;
                        for &(pk_hz, pk_amp) in &peaks {
                            if pk_amp >= min_partial && cents_diff(pk_hz, target) <= 34.0 {
                                pk = pk.max(pk_amp);
                            }
                        }
                        if pk >= min_partial {
                            half_odd_sal += pk / (2.0 * half_h).powf(0.52);
                        }
                    }
                }
                let octave_up_guard = if half_odd_sal > raw_sal * 0.22 {
                    0.28
                } else {
                    1.0
                };

                let score = raw_sal * subharm_guard * octave_up_guard;
                let f0_ref = if ref_den > 0.0 {
                    (ref_num / ref_den).clamp(min_hz, max_hz)
                } else {
                    cand_f0
                };
                if best_cand.is_none_or(|(_, bs)| score > bs) {
                    best_cand = Some((f0_ref, score));
                }
            }

            let min_req_score = if voice_idx == 0 {
                init_max * 0.24
            } else {
                (init_max * 0.32).max(first_voice_score * 0.26)
            };
            let Some((winner_hz, winner_score)) = best_cand else {
                break;
            };
            if winner_score < min_req_score {
                break;
            }
            if voice_idx == 0 {
                first_voice_score = winner_score;
            }
            selected_f0s.push(winner_hz);

            // Subtract energy explained by harmonics `1..=12` of `winner_hz`: remove `h=1` completely,
            // and subtract physical harmonic roll-off from `h>=2` so unshared partials vanish below
            // `min_partial` while genuine octave-doubled voices retain excess energy.
            let winner_h1 = peaks
                .iter()
                .filter(|&&(hz, _)| {
                    (hz - winner_hz).abs() <= (winner_hz * 0.022).max(main_lobe_hz)
                        || cents_diff(hz, winner_hz) <= 38.0
                })
                .map(|&(_, a)| a)
                .fold(0.0_f64, f64::max)
                .max(init_max * 0.25);
            for (pk_hz, pk_amp) in &mut peaks {
                for h in 1..=12usize {
                    let fh = winner_hz * h as f64;
                    if fh > max_eval_hz * 1.03 {
                        break;
                    }
                    let hz_tol = (fh * 0.024).max(main_lobe_hz * 1.25);
                    if (*pk_hz - fh).abs() <= hz_tol || cents_diff(*pk_hz, fh) <= 40.0 {
                        if h == 1 {
                            *pk_amp = 0.0;
                        } else {
                            let explained = winner_h1 * 1.25 / (h as f64).powf(0.65);
                            *pk_amp = (*pk_amp - explained).max(0.0);
                        }
                        break;
                    }
                }
            }
        }
        selected_f0s.sort_by(f64::total_cmp);
        out.push((center_s, selected_f0s));
        pos += hop;
    }
    out
}

/// Link frame-level multi-pitch detections into overlapping note events (supporting chords/dyads).
fn detect_multi_pitch_events(frames: &[(f64, Vec<f64>)]) -> Vec<DetectedAudioNote> {
    struct ActiveTrack {
        start_s: f64,
        end_s: f64,
        hzs: Vec<f64>,
        last_hz: f64,
        gap_frames: usize,
    }

    let mut completed: Vec<DetectedAudioNote> = Vec::new();
    let mut active: Vec<ActiveTrack> = Vec::new();

    let finalize_track = |tr: ActiveTrack, out: &mut Vec<DetectedAudioNote>| {
        if tr.hzs.len() >= 5 && (tr.end_s - tr.start_s) >= 0.045 {
            let mut sorted = tr.hzs;
            sorted.sort_by(f64::total_cmp);
            out.push(DetectedAudioNote {
                start_s: tr.start_s,
                end_s: tr.end_s,
                median_hz: sorted[sorted.len() / 2],
            });
        }
    };

    for &(t, ref f0s) in frames {
        let mut matched_f0 = vec![false; f0s.len()];
        let mut matched_tr = vec![false; active.len()];

        // Greedily associate closest `(track, f0)` pairs within <= 58 cents.
        loop {
            let mut best_pair: Option<(usize, usize, f64)> = None;
            for (ti, tr) in active.iter().enumerate() {
                if matched_tr[ti] {
                    continue;
                }
                for (fi, &hz) in f0s.iter().enumerate() {
                    if matched_f0[fi] {
                        continue;
                    }
                    let c = cents_diff(hz, tr.last_hz);
                    if c <= 58.0 && best_pair.is_none_or(|(_, _, bc)| c < bc) {
                        best_pair = Some((ti, fi, c));
                    }
                }
            }
            let Some((ti, fi, _)) = best_pair else {
                break;
            };
            matched_tr[ti] = true;
            matched_f0[fi] = true;
            active[ti].end_s = t + 0.020;
            active[ti].last_hz = f0s[fi];
            active[ti].hzs.push(f0s[fi]);
            active[ti].gap_frames = 0;
        }

        // Advance gap counter on unmatched active tracks and flush tracks that ended.
        let mut surviving = Vec::with_capacity(active.len() + f0s.len());
        for (ti, mut tr) in active.into_iter().enumerate() {
            if matched_tr[ti] {
                surviving.push(tr);
            } else {
                tr.gap_frames += 1;
                if tr.gap_frames >= 2 {
                    finalize_track(tr, &mut completed);
                } else {
                    surviving.push(tr);
                }
            }
        }

        // Spawn new tracks for newly entering voices.
        for (fi, &hz) in f0s.iter().enumerate() {
            if !matched_f0[fi] {
                surviving.push(ActiveTrack {
                    start_s: (t - 0.020).max(0.0),
                    end_s: t + 0.020,
                    hzs: vec![hz],
                    last_hz: hz,
                    gap_frames: 0,
                });
            }
        }
        active = surviving;
    }

    for tr in active {
        finalize_track(tr, &mut completed);
    }
    completed.sort_by(|a, b| {
        a.start_s
            .total_cmp(&b.start_s)
            .then_with(|| a.median_hz.total_cmp(&b.median_hz))
    });
    completed
}

fn match_notes_detailed(
    expected: &[&ExpectedEvent],
    detected: &[DetectedAudioNote],
    criteria: &PitchedNoteCriteria,
) -> (Vec<Option<usize>>, Vec<bool>, usize, usize) {
    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used = vec![false; detected.len()];
    let mut exp_to_det = vec![None; expected.len()];
    let mut matched_onset = 0usize;
    let mut matched_offset = 0usize;

    for (ei, exp) in expected.iter().enumerate() {
        let Some(exp_hz) = exp.hz else {
            continue;
        };
        let mut best: Option<(usize, f64)> = None;
        for (di, note) in detected.iter().enumerate() {
            if used[di] {
                continue;
            }
            let onset_err = (note.start_s - exp.onset_s).abs();
            if onset_err > onset_tol_s {
                continue;
            }
            let cents = cents_diff(note.median_hz, exp_hz);
            if cents <= criteria.pitch_tolerance_cents {
                let cost = onset_err * 1000.0 + cents;
                if best.is_none_or(|(_, bc)| cost < bc) {
                    best = Some((di, cost));
                }
            }
        }
        if let Some((di, _)) = best {
            used[di] = true;
            exp_to_det[ei] = Some(di);
            matched_onset += 1;
            let dur = (exp.offset_s - exp.onset_s).max(0.0);
            let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
                .max(dur * criteria.offset_tolerance_duration_fraction);
            if (detected[di].end_s - exp.offset_s).abs() <= off_tol {
                matched_offset += 1;
            }
        }
    }
    (exp_to_det, used, matched_onset, matched_offset)
}

pub(crate) fn evaluate_multi_pitch_and_mismatch_table(
    case_id: &str,
    scorer_version: ScorerVersion,
    expected: &[&ExpectedEvent],
    mono_frames: &[(f64, Option<f64>)],
    multi_frames: &[(f64, Vec<f64>)],
    criteria: &PitchedNoteCriteria,
) -> (MultiPitchEvaluationReport, CaseMismatchTable) {
    let mono_detected = detect_audio_pitched_events(mono_frames);
    let multi_detected = detect_multi_pitch_events(multi_frames);

    let (mono_map, mono_used, _, _) = match_notes_detailed(expected, &mono_detected, criteria);
    let (multi_map, multi_used, multi_on, multi_off) =
        match_notes_detailed(expected, &multi_detected, criteria);

    let overlaps: Vec<bool> = expected
        .iter()
        .enumerate()
        .map(|(i, a)| {
            expected.iter().enumerate().any(|(j, b)| {
                i != j && a.onset_s < b.offset_s - 0.025 && b.onset_s < a.offset_s - 0.025
            })
        })
        .collect();

    let poly_exp_count = overlaps.iter().filter(|&&o| o).count();
    let poly_matched_count = overlaps
        .iter()
        .enumerate()
        .filter(|&(i, &o)| o && multi_map[i].is_some())
        .count();

    let (mp_prec, mp_rec, mp_off_prec, mp_off_rec) = if expected.is_empty() {
        (None, None, None, None)
    } else if multi_detected.is_empty() {
        (Some(1.0), Some(0.0), Some(1.0), Some(0.0))
    } else {
        (
            Some(multi_on as f64 / multi_detected.len() as f64),
            Some(multi_on as f64 / expected.len() as f64),
            Some(multi_off as f64 / multi_detected.len() as f64),
            Some(multi_off as f64 / expected.len() as f64),
        )
    };

    let onset_tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut expected_rows = Vec::with_capacity(expected.len());
    for (ei, exp) in expected.iter().enumerate() {
        let dur = (exp.offset_s - exp.onset_s).max(0.0);
        let off_tol = (criteria.offset_tolerance_min_ms / 1000.0)
            .max(dur * criteria.offset_tolerance_duration_fraction);
        let mono_det = mono_map[ei].map(|di| &mono_detected[di]);
        let multi_det = multi_map[ei].map(|di| &multi_detected[di]);

        let classification = if let Some(md) = mono_det {
            let off_delta = md.end_s - exp.offset_s;
            if off_delta.abs() <= off_tol {
                "matched_exact"
            } else if off_delta > off_tol {
                "matched_onset_post_offset_resonance"
            } else {
                "matched_onset_early_cutoff"
            }
        } else if multi_det.is_some() {
            if overlaps[ei] {
                "polyphonic_masked_in_mono_matched_in_multipitch"
            } else {
                "matched_in_multipitch_only"
            }
        } else if let Some(exp_hz) = exp.hz {
            let has_oct = mono_detected.iter().any(|d| {
                (d.start_s - exp.onset_s).abs() <= onset_tol_s
                    && (cents_diff(d.median_hz, exp_hz * 2.0) <= criteria.pitch_tolerance_cents
                        || cents_diff(d.median_hz, exp_hz * 0.5) <= criteria.pitch_tolerance_cents)
            });
            if has_oct {
                "octave_error"
            } else {
                "missed_event"
            }
        } else {
            "missed_event"
        };

        expected_rows.push(NoteMismatchEntry {
            expected_index: ei,
            kind: exp.kind.clone(),
            expected_onset_s: exp.onset_s,
            expected_offset_s: exp.offset_s,
            expected_hz: exp.hz,
            overlaps_simultaneous_note: overlaps[ei],
            mono_matched: mono_det.is_some(),
            mono_detected_onset_s: mono_det.map(|d| d.start_s),
            mono_detected_offset_s: mono_det.map(|d| d.end_s),
            mono_detected_hz: mono_det.map(|d| d.median_hz),
            mono_onset_err_ms: mono_det.map(|d| (d.start_s - exp.onset_s) * 1000.0),
            mono_offset_err_ms: mono_det.map(|d| (d.end_s - exp.offset_s) * 1000.0),
            mono_cents_err: mono_det
                .zip(exp.hz)
                .map(|(d, eh)| cents_diff(d.median_hz, eh)),
            multi_pitch_matched: multi_det.is_some(),
            multi_detected_onset_s: multi_det.map(|d| d.start_s),
            multi_detected_offset_s: multi_det.map(|d| d.end_s),
            multi_detected_hz: multi_det.map(|d| d.median_hz),
            classification: classification.to_string(),
        });
    }

    let mut unmatched_rows = Vec::new();
    for (di, det) in mono_detected.iter().enumerate() {
        if mono_used[di] {
            continue;
        }
        let continues_active = expected.iter().any(|e| {
            e.hz.is_some_and(|eh| {
                det.start_s >= e.onset_s
                    && det.start_s <= e.offset_s + 0.050
                    && cents_diff(det.median_hz, eh) <= 65.0
            })
        });
        let post_offset_resonance = expected.iter().any(|e| {
            e.hz.is_some_and(|eh| {
                det.start_s > e.offset_s
                    && det.start_s <= e.offset_s + 1.25
                    && (cents_diff(det.median_hz, eh) <= 65.0
                        || cents_diff(det.median_hz, eh * 2.0) <= 65.0)
            })
        });
        let cls = if continues_active {
            "over_segmented_continuation"
        } else if post_offset_resonance {
            "post_offset_sympathetic_resonance"
        } else {
            "spurious_false_excitation"
        };
        unmatched_rows.push(UnmatchedDetectedEntry {
            detector: "mono_yin_v1_1".to_string(),
            detected_index: di,
            start_s: det.start_s,
            end_s: det.end_s,
            median_hz: det.median_hz,
            classification: cls.to_string(),
        });
    }
    for (di, det) in multi_detected.iter().enumerate() {
        if multi_used[di] {
            continue;
        }
        let post_offset_resonance = expected.iter().any(|e| {
            e.hz.is_some_and(|eh| {
                det.start_s >= e.onset_s
                    && det.start_s <= e.offset_s + 1.25
                    && (cents_diff(det.median_hz, eh) <= 65.0
                        || cents_diff(det.median_hz, eh * 2.0) <= 65.0)
            })
        });
        unmatched_rows.push(UnmatchedDetectedEntry {
            detector: "multi_pitch_salience_v2_0".to_string(),
            detected_index: di,
            start_s: det.start_s,
            end_s: det.end_s,
            median_hz: det.median_hz,
            classification: if post_offset_resonance {
                "post_offset_or_sustained_partial_resonance".to_string()
            } else {
                "spurious_false_excitation".to_string()
            },
        });
    }

    (
        MultiPitchEvaluationReport {
            max_polyphony: MULTI_PITCH_MAX_POLYPHONY,
            expected_event_count: expected.len(),
            detected_event_count: multi_detected.len(),
            multi_pitch_precision: mp_prec,
            multi_pitch_recall: mp_rec,
            multi_pitch_offset_precision: mp_off_prec,
            multi_pitch_offset_recall: mp_off_rec,
            polyphonic_overlap_expected_count: poly_exp_count,
            polyphonic_overlap_matched_count: poly_matched_count,
        },
        CaseMismatchTable {
            case_id: case_id.to_string(),
            scorer_version: scorer_version.version_id().to_string(),
            expected_notes: expected_rows,
            unmatched_detected_notes: unmatched_rows,
        },
    )
}

fn pearson_corr(xs: &[f64], ys: &[f64]) -> Option<f64> {
    if xs.len() != ys.len() || xs.len() < 3 {
        return None;
    }
    if xs.iter().any(|x| !x.is_finite()) || ys.iter().any(|y| !y.is_finite()) {
        return None;
    }
    let n = xs.len() as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let mut num = 0.0_f64;
    let mut vx = 0.0_f64;
    let mut vy = 0.0_f64;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    let den = (vx * vy).sqrt();
    if !den.is_finite() || den <= 1e-15 || !num.is_finite() {
        return None;
    }
    let ratio = num / den;
    if !ratio.is_finite() {
        return None;
    }
    Some(ratio.clamp(-1.0, 1.0))
}

/// Explicit frame-level pitch-coverage decomposition from aligned `(reference, reconstructed)` F0 streams.
///
/// Enforces:
/// - `missed_reference_voicing = reference_voiced_frames - jointly_voiced_frames`
/// - `false_reconstructed_voicing = reconstructed_voiced_frames - jointly_voiced_frames`
/// - `conditional_pitch_accuracy = correct_jointly_voiced_frames / jointly_voiced_frames` (`None` when `0`)
/// - `correct_reference_pitch_coverage = correct_jointly_voiced_frames / reference_voiced_frames` (`None` when `0`)
pub fn evaluate_pitch_coverage_from_frames(
    ref_frames: &[(f64, Option<f64>)],
    rec_frames: &[(f64, Option<f64>)],
    pitch_tolerance_cents: f64,
) -> PitchCoverageReport {
    let total_frames = ref_frames.len().min(rec_frames.len());
    let mut reference_voiced_frames = 0usize;
    let mut reconstructed_voiced_frames = 0usize;
    let mut jointly_voiced_frames = 0usize;
    let mut correct_jointly_voiced_frames = 0usize;

    for i in 0..total_frames {
        let r_opt = ref_frames[i].1;
        let d_opt = rec_frames[i].1;
        if r_opt.is_some() {
            reference_voiced_frames += 1;
        }
        if d_opt.is_some() {
            reconstructed_voiced_frames += 1;
        }
        if let (Some(r), Some(d)) = (r_opt, d_opt) {
            jointly_voiced_frames += 1;
            if cents_diff(d, r) <= pitch_tolerance_cents {
                correct_jointly_voiced_frames += 1;
            }
        }
    }

    let missed_reference_voicing = reference_voiced_frames.saturating_sub(jointly_voiced_frames);
    let false_reconstructed_voicing =
        reconstructed_voiced_frames.saturating_sub(jointly_voiced_frames);
    let reference_unvoiced_frames = total_frames.saturating_sub(reference_voiced_frames);

    PitchCoverageReport {
        comparison_basis:
            "independent_acoustic_reference_vs_reconstructed_yin_v1_1_no_octave_folding".to_string(),
        pitch_tolerance_cents,
        zero_denominator_policy: "explicit_null_when_denominator_zero_no_nan_no_octave_folding"
            .to_string(),
        total_frames,
        reference_voiced_frames,
        reconstructed_voiced_frames,
        jointly_voiced_frames,
        correct_jointly_voiced_frames,
        missed_reference_voicing,
        false_reconstructed_voicing,
        reference_unvoiced_frames,
        conditional_pitch_accuracy: if jointly_voiced_frames > 0 {
            Some(correct_jointly_voiced_frames as f64 / jointly_voiced_frames as f64)
        } else {
            None
        },
        correct_reference_pitch_coverage: if reference_voiced_frames > 0 {
            Some(correct_jointly_voiced_frames as f64 / reference_voiced_frames as f64)
        } else {
            None
        },
        missed_reference_voicing_rate: if reference_voiced_frames > 0 {
            Some(missed_reference_voicing as f64 / reference_voiced_frames as f64)
        } else {
            None
        },
        false_reconstructed_voicing_rate: if reference_unvoiced_frames > 0 {
            Some(false_reconstructed_voicing as f64 / reference_unvoiced_frames as f64)
        } else {
            None
        },
    }
}

pub fn evaluate_pitch_coverage(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
) -> PitchCoverageReport {
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let dry_frames = compute_audio_pitch_frames_for_capability(dry, rate, source_cap);
    evaluate_pitch_coverage_from_frames(&ref_frames, &dry_frames, 50.0)
}

/// Independent continuous pitch-contour, expression-velocity (bend/vibrato), and envelope comparator
/// between original `reference` PCM and rendered `dry` PCM (kept distinct from human ground-truth JAMS).
pub fn evaluate_reference_vs_dry_contour(
    reference: &[f32],
    dry: &[f32],
    rate: u32,
    source_cap: SourceAnalysisCapability,
) -> ContourEvaluationReport {
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let dry_frames = compute_audio_pitch_frames_for_capability(dry, rate, source_cap);
    let coverage = evaluate_pitch_coverage_from_frames(&ref_frames, &dry_frames, 50.0);
    let len = coverage.total_frames;
    let ref_voiced = coverage.reference_voiced_frames;
    let dry_voiced = coverage.reconstructed_voiced_frames;
    let both_voiced = coverage.jointly_voiced_frames;
    let within_50c = coverage.correct_jointly_voiced_frames;

    let mut agree_voicing = 0usize;
    let mut within_25c = 0usize;
    let mut oct_errors = 0usize;
    let mut non_oct_cents: Vec<f64> = Vec::new();
    let mut all_cents: Vec<f64> = Vec::new();

    for i in 0..len {
        let r_opt = ref_frames[i].1;
        let d_opt = dry_frames[i].1;
        if r_opt.is_some() == d_opt.is_some() {
            agree_voicing += 1;
        }
        if let (Some(r), Some(d)) = (r_opt, d_opt) {
            let c = cents_diff(d, r);
            all_cents.push(c);
            if c <= 25.0 {
                within_25c += 1;
            }
            if (c - 1200.0).abs() <= 100.0 || (c - 2400.0).abs() <= 120.0 {
                oct_errors += 1;
            } else {
                non_oct_cents.push(c);
            }
        }
    }

    // Evaluate bend/vibrato/transition pitch-velocity correlation on expressive contiguous voiced runs.
    let mut vel_ref = Vec::new();
    let mut vel_dry = Vec::new();
    let mut idx = 0usize;
    while idx < len {
        if ref_frames[idx].1.is_none() || dry_frames[idx].1.is_none() {
            idx += 1;
            continue;
        }
        let start = idx;
        while idx < len && ref_frames[idx].1.is_some() && dry_frames[idx].1.is_some() {
            idx += 1;
        }
        let end = idx;
        if end - start >= 6 {
            let r_run: Vec<f64> = (start..end).filter_map(|k| ref_frames[k].1).collect();
            let d_run: Vec<f64> = (start..end).filter_map(|k| dry_frames[k].1).collect();
            let run_len = r_run.len().min(d_run.len());
            if run_len >= 6 {
                let r_min = r_run[..run_len]
                    .iter()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                let r_max = r_run[..run_len].iter().copied().fold(0.0_f64, f64::max);
                let span_cents = cents_diff(r_max, r_min);
                // Include expressive runs (>= 16 cents span: vibrato, bends, slides, expressive portamento)
                // that are free of octave jumps inside the run.
                if (16.0..=700.0).contains(&span_cents) {
                    for k in 0..(run_len - 2) {
                        let dr = 1200.0 * (r_run[k + 2] / r_run[k]).log2();
                        let dd = 1200.0 * (d_run[k + 2] / d_run[k]).log2();
                        if dr.abs() <= 250.0 && dd.abs() <= 250.0 {
                            vel_ref.push(dr);
                            vel_dry.push(dd);
                        }
                    }
                }
            }
        }
    }
    let pitch_velocity_correlation = if vel_ref.len() >= 4 {
        let n = vel_ref.len() as f64;
        let mr = vel_ref.iter().sum::<f64>() / n;
        let vr = vel_ref.iter().map(|v| (v - mr).powi(2)).sum::<f64>() / n;
        let md = vel_dry.iter().sum::<f64>() / n;
        let vd = vel_dry.iter().map(|v| (v - md).powi(2)).sum::<f64>() / n;
        if vr.sqrt() >= 1.5 && vd.sqrt() < 0.15 {
            Some(0.0)
        } else {
            pearson_corr(&vel_ref, &vel_dry)
        }
    } else {
        None
    };

    // 10 ms RMS envelope correlation
    let hop = ((rate as usize) / 100).max(1);
    let n_env = reference.len().min(dry.len()) / hop;
    let mut ref_env = Vec::with_capacity(n_env);
    let mut dry_env = Vec::with_capacity(n_env);
    for k in 0..n_env {
        let a = k * hop;
        let b = a + hop;
        let r_rms = (reference[a..b]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        let d_rms = (dry[a..b]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / hop as f64)
            .sqrt();
        ref_env.push(r_rms);
        dry_env.push(d_rms);
    }

    let contour_median_abs_cents = if !all_cents.is_empty() {
        all_cents.sort_by(f64::total_cmp);
        Some(all_cents[all_cents.len() / 2])
    } else {
        None
    };

    ContourEvaluationReport {
        comparison_basis:
            "independent_acoustic_reference_vs_dry_yin_v1_1 (distinct from external human annotations)"
                .to_string(),
        total_frames: len,
        reference_voiced_frames: ref_voiced,
        dry_voiced_frames: dry_voiced,
        both_voiced_frames: both_voiced,
        reconstructed_voiced_frames: dry_voiced,
        jointly_voiced_frames: both_voiced,
        correct_jointly_voiced_frames: within_50c,
        missed_reference_voicing: coverage.missed_reference_voicing,
        false_reconstructed_voicing: coverage.false_reconstructed_voicing,
        voicing_agreement_rate: if len > 0 {
            agree_voicing as f64 / len as f64
        } else {
            1.0
        },
        conditional_pitch_accuracy: coverage.conditional_pitch_accuracy,
        correct_reference_pitch_coverage: coverage.correct_reference_pitch_coverage,
        contour_within_50c_rate: if both_voiced > 0 {
            Some(within_50c as f64 / both_voiced as f64)
        } else {
            None
        },
        contour_within_25c_rate: if both_voiced > 0 {
            Some(within_25c as f64 / both_voiced as f64)
        } else {
            None
        },
        contour_cents_mae: (!non_oct_cents.is_empty())
            .then(|| non_oct_cents.iter().sum::<f64>() / non_oct_cents.len() as f64),
        contour_median_abs_cents,
        contour_raw_octave_error_rate: if both_voiced > 0 {
            Some(oct_errors as f64 / both_voiced as f64)
        } else {
            None
        },
        pitch_velocity_correlation,
        envelope_correlation: pearson_corr(&ref_env, &dry_env),
    }
}

/// Separate legitimate physical resonance (causal, monotonically decaying post-offset modal/sympathetic
/// release corroborated by reference acoustic energy) from false excitation (unprompted energy attacks,
/// spurious unrelated pitches, or hallucinations during reference silence).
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
        if rate == 0 || buf.is_empty() {
            return 0.0;
        }
        let half = ((rate as usize) / 50).max(1); // +/- 20 ms (40 ms acoustic support)
        let center = ((t_s * f64::from(rate)).round() as usize).min(buf.len() - 1);
        let lo = center.saturating_sub(half);
        let hi = (center + half).min(buf.len());
        if hi <= lo {
            return 0.0;
        }
        (buf[lo..hi]
            .iter()
            .map(|&s| f64::from(s) * f64::from(s))
            .sum::<f64>()
            / (hi - lo) as f64)
            .sqrt()
    };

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
            while mp_cursor + 1 < dry_multi_frames.len()
                && (dry_multi_frames[mp_cursor + 1].0 - t).abs()
                    <= (dry_multi_frames[mp_cursor].0 - t).abs()
            {
                mp_cursor += 1;
            }
            let d_rms = rms_at(dry, t);
            for (ei, exp) in pitched_expected.iter().enumerate() {
                if t >= exp.offset_s && t <= exp.offset_s + 1.50 {
                    min_dry_rms_since_offset[ei] = min_dry_rms_since_offset[ei].min(d_rms);
                }
            }

            let inside_nominal = pitched_expected
                .iter()
                .any(|e| t >= (e.onset_s - 0.030).max(0.0) && t <= e.offset_s + 0.065);
            if inside_nominal {
                continue;
            }
            outside_total += 1;

            let active_hz: Option<f64> = mono_opt.or_else(|| {
                dry_multi_frames
                    .get(mp_cursor)
                    .filter(|&&(mt, _)| (mt - t).abs() <= 0.008)
                    .and_then(|(_, v)| v.first().copied())
            });
            let Some(hz) = active_hz else {
                continue;
            };
            total_voiced += 1;

            let r_rms = rms_at(reference, t);
            if r_rms < REF_SILENCE_RMS {
                false_exc_frames += 1;
                silent_hallucination += 1;
                continue;
            }

            // Check if `hz` is a causal decaying continuation of a recently ended expected note.
            let mut matched_causal = false;
            let mut had_pitch_match_but_reattacked = false;
            for (ei, exp) in pitched_expected.iter().enumerate() {
                let Some(exp_hz) = exp.hz else {
                    continue;
                };
                if t > exp.offset_s && t <= exp.offset_s + 1.50 {
                    let pitch_matches =
                        cents_diff(hz, exp_hz) <= 60.0 || cents_diff(hz, exp_hz * 2.0) <= 55.0;
                    if pitch_matches {
                        let min_seen = min_dry_rms_since_offset[ei];
                        // Allow <= +2.8 dB (1.38x) modal beating ripple; > +2.8 dB rise is a new excitation!
                        if d_rms <= min_seen * 1.38 + 1.5e-3 {
                            matched_causal = true;
                            break;
                        } else {
                            had_pitch_match_but_reattacked = true;
                        }
                    }
                }
            }

            if matched_causal {
                resonance_frames += 1;
            } else {
                false_exc_frames += 1;
                if had_pitch_match_but_reattacked {
                    unprompted_attack += 1;
                } else {
                    spurious_pitch += 1;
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

    // Unannotated / control fallback: compare dry voicing against reference unvoiced/silent intervals.
    let ref_frames = compute_audio_pitch_frames_for_capability(reference, rate, source_cap);
    let len = ref_frames.len().min(dry_mono_frames.len());
    let mut last_ref_voiced: Option<(f64, f64, f64)> = None; // (time_s, hz, min_dry_rms)
    for i in 0..len {
        let (t, r_opt) = ref_frames[i];
        let d_opt = dry_mono_frames[i].1;
        let d_rms = rms_at(dry, t);
        if let Some(r_hz) = r_opt {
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

fn sanitize_tsv_cell(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c == '\t' || c == '\r' || c == '\n' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    if matches!(cleaned.chars().next(), Some('=' | '+' | '-' | '@')) {
        format!("'{cleaned}")
    } else {
        cleaned
    }
}

pub(crate) fn format_mismatch_table_tsv(table: &CaseMismatchTable) -> String {
    let mut lines = Vec::new();
    lines.push(
        "section\tindex_or_detector\tkind\tonset_s\toffset_s\thz\toverlaps\tmono_matched\tmono_onset_s\tmono_offset_s\tmono_hz\tmono_onset_err_ms\tmono_offset_err_ms\tmono_cents_err\tmulti_matched\tmulti_onset_s\tmulti_offset_s\tmulti_hz\tclassification"
            .to_string(),
    );
    let opt_f = |v: Option<f64>| v.map_or_else(|| "-".to_string(), |x| format!("{x:.4}"));
    for row in &table.expected_notes {
        lines.push(format!(
            "expected\t{}\t{}\t{:.6}\t{:.6}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.expected_index,
            sanitize_tsv_cell(&row.kind),
            row.expected_onset_s,
            row.expected_offset_s,
            opt_f(row.expected_hz),
            row.overlaps_simultaneous_note,
            row.mono_matched,
            opt_f(row.mono_detected_onset_s),
            opt_f(row.mono_detected_offset_s),
            opt_f(row.mono_detected_hz),
            opt_f(row.mono_onset_err_ms),
            opt_f(row.mono_offset_err_ms),
            opt_f(row.mono_cents_err),
            row.multi_pitch_matched,
            opt_f(row.multi_detected_onset_s),
            opt_f(row.multi_detected_offset_s),
            opt_f(row.multi_detected_hz),
            sanitize_tsv_cell(&row.classification),
        ));
    }
    for u in &table.unmatched_detected_notes {
        lines.push(format!(
            "unmatched_detected\t{}:{}\tpitched\t{:.6}\t{:.6}\t{:.4}\tfalse\tfalse\t-\t-\t-\t-\t-\t-\tfalse\t-\t-\t-\t{}",
            sanitize_tsv_cell(&u.detector),
            u.detected_index,
            u.start_s,
            u.end_s,
            u.median_hz,
            sanitize_tsv_cell(&u.classification),
        ));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Independent RMS-envelope transient detector for unpitched percussion scoring.
fn detect_energy_onsets_s(samples: &[f32], rate: u32) -> Vec<f64> {
    if rate == 0 {
        return Vec::new();
    }
    let hop = ((rate as usize) / 200).max(1); // 5 ms hop
    let win = hop * 2;
    let mut energies = Vec::new();
    let mut pos = 0usize;
    while pos + win <= samples.len() {
        let rms = (samples[pos..pos + win]
            .iter()
            .map(|&s| {
                let x = if s.is_finite() { f64::from(s) } else { 0.0 };
                x * x
            })
            .sum::<f64>()
            / win as f64)
            .sqrt();
        energies.push(rms);
        pos += hop;
    }
    let mut onsets = Vec::new();
    let min_gap_frames = 8; // 40 ms refractory
    let mut last_idx: Option<usize> = None;
    for i in 0..energies.len() {
        let prev = if i == 0 { 0.0 } else { energies[i - 1] };
        let curr = energies[i];
        if curr > 0.025 && curr > prev * 2.5 && last_idx.is_none_or(|l| i >= l + min_gap_frames) {
            onsets.push((i * hop) as f64 / f64::from(rate));
            last_idx = Some(i);
        }
    }
    onsets
}

pub(crate) fn score_unpitched_events(
    expected: &[&ExpectedEvent],
    dry: &[f32],
    rate: u32,
    criteria: &UnpitchedHitCriteria,
) -> (f64, f64) {
    let detected = detect_energy_onsets_s(dry, rate);
    if expected.is_empty() && detected.is_empty() {
        return (1.0, 1.0);
    }
    if expected.is_empty() {
        return (0.0, 1.0);
    }
    if detected.is_empty() {
        return (1.0, 0.0);
    }
    let tol_s = criteria.onset_tolerance_ms / 1000.0;
    let mut used = vec![false; detected.len()];
    let mut matched = 0usize;
    for exp in expected {
        let mut best: Option<(usize, f64)> = None;
        for (idx, &t) in detected.iter().enumerate() {
            if used[idx] {
                continue;
            }
            let err = (t - exp.onset_s).abs();
            if err <= tol_s && best.is_none_or(|(_, e)| err < e) {
                best = Some((idx, err));
            }
        }
        if let Some((idx, _)) = best {
            used[idx] = true;
            matched += 1;
        }
    }
    (
        matched as f64 / detected.len() as f64,
        matched as f64 / expected.len() as f64,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::digest;
    use crate::source_qualification::controls::synthesize_builtin_control;
    use crate::source_qualification::types::QualificationCriteria;
    use std::f64::consts::TAU;
    use std::path::Path;

    fn criteria_path() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../spectracraft-mono/source-qualification/criteria.json")
    }

    #[test]
    fn r10_corrupted_dry_audio_fails_independent_pitch_scoring() {
        let rate = 48_000_u32;
        let expected = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.15,
                offset_s: 0.65,
                hz: Some(220.0),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.75,
                offset_s: 1.25,
                hz: Some(330.0),
            },
        ];
        let exp_refs: Vec<&ExpectedEvent> = expected.iter().collect();

        // Synthesize audio with an octave error on the second note (660 Hz instead of 330 Hz)
        let mut bad_dry = vec![0.0_f32; rate as usize * 2];
        for (onset, offset, hz) in [(0.15, 0.65, 220.0), (0.75, 1.25, 660.0)] {
            let s = (onset * rate as f64) as usize;
            let e = (offset * rate as f64) as usize;
            for (offset_idx, sample) in bad_dry[s..e].iter_mut().enumerate() {
                let lt = offset_idx as f64 / rate as f64;
                *sample = (0.3 * (TAU * hz * lt).sin()) as f32;
            }
        }
        let frames = compute_audio_pitch_frames(&bad_dry, rate);
        let note_criteria = PitchedNoteCriteria {
            min_precision: 0.95,
            min_recall: 0.95,
            onset_tolerance_ms: 50.0,
            pitch_tolerance_cents: 50.0,
            offset_tolerance_min_ms: 50.0,
            offset_tolerance_duration_fraction: 0.20,
            allow_octave_folding: false,
        };
        let cont_criteria = ContinuousVoicedPitchCriteria {
            min_frame_accuracy_within_cents: 0.95,
            pitch_tolerance_cents: 50.0,
            max_raw_octave_error_rate: 0.01,
            count_unresolved_as_incorrect: true,
        };
        let (prec, rec, _, _) = score_pitched_events_from_audio(&exp_refs, &frames, &note_criteria);
        assert!(
            rec < 0.95 || prec < 0.95,
            "Octave-shifted dry audio must fail pitched event scoring (p={prec}, r={rec})"
        );
        let (acc, oct_err) =
            score_continuous_voiced_pitch(&exp_refs, &frames, &cont_criteria).expect("cont score");
        assert!(acc < 0.6, "Expected low continuous accuracy, got {acc}");
        assert!(
            oct_err > 0.3,
            "Expected high raw octave error rate, got {oct_err}"
        );
    }

    #[test]
    fn section6_independent_scorer_audit_without_production_renderer() {
        let criteria_bytes = std::fs::read(criteria_path()).expect("read criteria.json");
        assert_eq!(
            digest::sha256(&criteria_bytes),
            "32e0ac43acbb272ba9905d1b08ca96a138d49b60b9d8c9c93770747d6dc76e96",
            "Frozen criteria.json digest must never be modified or weakened"
        );
        let criteria: QualificationCriteria =
            serde_json::from_slice(&criteria_bytes).expect("parse criteria.json");
        assert!(!criteria.musical_targets.pitched_notes.allow_octave_folding);

        let rate = 48_000_u32;
        let fs = f64::from(rate);

        // 1. Low bass fundamental (E1 = 41.20 Hz) + pre-onset silence guard (0% false voicing)
        let mut bass_sig = vec![0.0_f32; rate as usize * 2];
        let s1 = (0.30 * fs) as usize;
        let e1 = (1.20 * fs) as usize;
        for (i, slot) in bass_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.010).min(1.0) * (-(lt / 0.70)).exp();
            *slot =
                (0.32 * env * ((TAU * 41.20 * lt).sin() + 0.40 * (TAU * 82.40 * lt).sin())) as f32;
        }
        let exp_bass = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(41.20),
        }];
        let exp_bass_refs: Vec<&ExpectedEvent> = exp_bass.iter().collect();
        let bass_frames = compute_audio_pitch_frames_for_capability(
            &bass_sig,
            rate,
            SourceAnalysisCapability::LowRegisterBassPitched,
        );
        let (bp, br, _, _) = score_pitched_events_from_audio(
            &exp_bass_refs,
            &bass_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let (b_acc, b_oct) = score_continuous_voiced_pitch(
            &exp_bass_refs,
            &bass_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        let b_fv = score_unvoiced_false_voicing_rate(&exp_bass_refs, &bass_frames).unwrap();
        assert_eq!((bp, br), (1.0, 1.0), "low bass 41.20 Hz onset match");
        assert!(
            b_acc >= 0.98 && b_oct == 0.0,
            "low bass acc={b_acc}, oct={b_oct}"
        );
        assert_eq!(
            b_fv, 0.0,
            "pre-onset half-window silence must produce 0 false voicing"
        );

        // 2. Low brass fundamental (D1 = 36.71 Hz)
        let mut tuba_sig = vec![0.0_f32; rate as usize * 2];
        for (i, slot) in tuba_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.025).min(1.0);
            *slot = (0.30
                * env
                * ((TAU * 36.71 * lt).sin()
                    + 0.50 * (TAU * 73.42 * lt).sin()
                    + 0.25 * (TAU * 110.13 * lt).sin())) as f32;
        }
        let exp_tuba = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(36.71),
        }];
        let exp_tuba_refs: Vec<&ExpectedEvent> = exp_tuba.iter().collect();
        let tuba_frames = compute_audio_pitch_frames_for_capability(
            &tuba_sig,
            rate,
            SourceAnalysisCapability::BrassPitched,
        );
        let (tp, tr, _, _) = score_pitched_events_from_audio(
            &exp_tuba_refs,
            &tuba_frames,
            &criteria.musical_targets.pitched_notes,
        );
        let (t_acc, t_oct) = score_continuous_voiced_pitch(
            &exp_tuba_refs,
            &tuba_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert_eq!((tp, tr), (1.0, 1.0));
        assert!(t_acc >= 0.98 && t_oct == 0.0);

        // 3. Solo voice vibrato (+/- 30 cents at 5.5 Hz around 220 Hz)
        let mut vib_sig = vec![0.0_f32; rate as usize * 2];
        let mut phase = 0.0_f64;
        for (i, slot) in vib_sig[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let cents_mod = 30.0 * (TAU * 5.5 * lt).sin();
            let inst_hz = 220.0 * 2.0_f64.powf(cents_mod / 1200.0);
            phase += TAU * inst_hz / fs;
            *slot = (0.28 * (phase.sin() + 0.35 * (2.0 * phase).sin())) as f32;
        }
        let exp_vib = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.30,
            offset_s: 1.20,
            hz: Some(220.0),
        }];
        let exp_vib_refs: Vec<&ExpectedEvent> = exp_vib.iter().collect();
        let vib_frames = compute_audio_pitch_frames_for_capability(
            &vib_sig,
            rate,
            SourceAnalysisCapability::SoloVoice,
        );
        let (v_acc, v_oct) = score_continuous_voiced_pitch(
            &exp_vib_refs,
            &vib_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert!(
            v_acc >= 0.95 && v_oct == 0.0,
            "vibrato acc={v_acc}, oct={v_oct}"
        );

        // 4. Continuous pitch bend (196 Hz -> 220 Hz = +200 cents bend -> single continuous contour)
        let mut bend_sig = vec![0.0_f32; rate as usize * 2];
        let mut b_phase = 0.0_f64;
        for (i, slot) in bend_sig[s1..e1].iter_mut().enumerate() {
            let frac = i as f64 / (e1 - s1) as f64;
            let inst_hz = 196.0 * 2.0_f64.powf((200.0 * frac) / 1200.0);
            b_phase += TAU * inst_hz / fs;
            *slot = (0.28 * (b_phase.sin() + 0.30 * (2.0 * b_phase).sin())) as f32;
        }
        let bend_frames = compute_audio_pitch_frames_for_capability(
            &bend_sig,
            rate,
            SourceAnalysisCapability::GuitarPitched,
        );
        let voiced_bend: Vec<f64> = bend_frames.iter().filter_map(|&(_, f)| f).collect();
        assert!(voiced_bend.len() >= 75);
        assert!((voiced_bend.first().unwrap() - 196.0).abs() < 6.0);
        assert!((voiced_bend.last().unwrap() - 220.0).abs() < 6.0);

        // 5. Natural exponential release decay
        let mut decay_sig = vec![0.0_f32; rate as usize * 2];
        let sd = (0.20 * fs) as usize;
        let ed = (1.60 * fs) as usize;
        for (i, slot) in decay_sig[sd..ed].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (-lt / 0.22).exp();
            *slot = (0.35 * env * (TAU * 330.0 * lt).sin()) as f32;
        }
        let decay_frames = compute_audio_pitch_frames_for_capability(
            &decay_sig,
            rate,
            SourceAnalysisCapability::KeyboardStruckPitched,
        );
        let decay_events = detect_audio_pitched_events(&decay_frames);
        assert_eq!(
            decay_events.len(),
            1,
            "natural decay must not fragment into multiple events"
        );
        assert!(cents_diff(decay_events[0].median_hz, 330.0) < 10.0);

        // 6. Unvoiced broadband breath/fricative noise + silence -> 0% false voicing
        let mut noise_sig = vec![0.0_f32; rate as usize * 2];
        let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
        for slot in &mut noise_sig[s1..e1] {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((rng >> 32) as f64 / f64::from(u32::MAX)) * 2.0 - 1.0;
            *slot = (0.12 * u) as f32;
        }
        let noise_frames = compute_audio_pitch_frames_for_capability(
            &noise_sig,
            rate,
            SourceAnalysisCapability::SoloVoice,
        );
        let noise_fv = score_unvoiced_false_voicing_rate(&[], &noise_frames).unwrap();
        assert_eq!(
            noise_fv, 0.0,
            "broadband aperiodic noise must report 0 false voicing"
        );

        // 7. Octave error injection on low brass (73.42 Hz synthesized vs 36.71 Hz expected -> MUST FAIL)
        let mut oct_bad = vec![0.0_f32; rate as usize * 2];
        for (i, slot) in oct_bad[s1..e1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.30 * (TAU * 73.42 * lt).sin()) as f32;
        }
        let oct_frames = compute_audio_pitch_frames_for_capability(
            &oct_bad,
            rate,
            SourceAnalysisCapability::BrassPitched,
        );
        let (oct_acc, oct_err) = score_continuous_voiced_pitch(
            &exp_tuba_refs,
            &oct_frames,
            &criteria.musical_targets.continuous_voiced_pitch,
        )
        .unwrap();
        assert_eq!(oct_acc, 0.0);
        assert!(
            oct_err
                > criteria
                    .musical_targets
                    .continuous_voiced_pitch
                    .max_raw_octave_error_rate,
            "2f octave error must exceed 1% ceiling without octave folding (got {oct_err})"
        );

        // 8. Pitched percussion mallet strikes (523.25 Hz + 4f overtone) & high woodwind (2637 Hz)
        let mut mallet_sig = vec![0.0_f32; rate as usize * 2];
        for (on, off, hz) in [(0.20, 0.75, 523.25), (0.90, 1.50, 2637.02)] {
            let ms = (on * fs) as usize;
            let me = (off * fs) as usize;
            for (i, slot) in mallet_sig[ms..me].iter_mut().enumerate() {
                let lt = i as f64 / fs;
                let env = (lt / 0.004).min(1.0) * (-lt / 0.45).exp();
                *slot = (0.30 * env * ((TAU * hz * lt).sin() + 0.20 * (TAU * 4.0 * hz * lt).sin()))
                    as f32;
            }
        }
        let exp_mallet = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.75,
                hz: Some(523.25),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.90,
                offset_s: 1.50,
                hz: Some(2637.02),
            },
        ];
        let exp_mallet_refs: Vec<&ExpectedEvent> = exp_mallet.iter().collect();
        let mallet_frames = compute_audio_pitch_frames_for_capability(
            &mallet_sig,
            rate,
            SourceAnalysisCapability::PitchedPercussionModal,
        );
        let (mp, mr, _, _) = score_pitched_events_from_audio(
            &exp_mallet_refs,
            &mallet_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert_eq!((mp, mr), (1.0, 1.0));

        // 9. Unpitched percussion noise transients
        let unpitched_buf = synthesize_builtin_control(
            "builtin:ctrl_unpitched_percussion_clicks",
            rate,
            rate as usize * 2,
        )
        .unwrap();
        let exp_hits = [
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 0.20,
                offset_s: 0.28,
                hz: None,
            },
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 0.70,
                offset_s: 0.78,
                hz: None,
            },
            ExpectedEvent {
                kind: "unpitched".to_string(),
                onset_s: 1.20,
                offset_s: 1.28,
                hz: None,
            },
        ];
        let exp_hit_refs: Vec<&ExpectedEvent> = exp_hits.iter().collect();
        let (up, ur) = score_unpitched_events(
            &exp_hit_refs,
            &unpitched_buf,
            rate,
            &criteria.musical_targets.unpitched_hits,
        );
        assert_eq!((up, ur), (1.0, 1.0));
    }

    #[test]
    fn priority1_and_2_multipitch_contour_and_resonance_vs_false_excitation_audit() {
        let rate = 48_000_u32;
        let fs = f64::from(rate);
        let criteria: QualificationCriteria =
            serde_json::from_str(&std::fs::read_to_string(criteria_path()).unwrap()).unwrap();

        // 1. Priority 1: Identical audio evaluated under V1_0 vs V1_1 isolates pre-onset YIN boundary delta
        let mut onset_sig = vec![0.0_f32; rate as usize * 2];
        let on_i = (0.40 * fs) as usize;
        let off_i = (0.95 * fs) as usize;
        for (i, slot) in onset_sig[on_i..off_i].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.32 * (TAU * 330.0 * lt).sin() + 0.16 * (TAU * 660.0 * lt).sin()) as f32;
        }
        let v1_0_frames = compute_audio_pitch_frames_for_scorer(
            &onset_sig,
            rate,
            SourceAnalysisCapability::GuitarPitched,
            ScorerVersion::V1_0Checkpoint5Mono,
        );
        let v1_1_frames = compute_audio_pitch_frames_for_scorer(
            &onset_sig,
            rate,
            SourceAnalysisCapability::GuitarPitched,
            ScorerVersion::V1_1Checkpoint6Mono,
        );
        let v1_0_pre = v1_0_frames
            .iter()
            .filter(|&&(t, f0)| t < 0.395 && f0.is_some())
            .count();
        let v1_1_pre = v1_1_frames
            .iter()
            .filter(|&&(t, f0)| t < 0.395 && f0.is_some())
            .count();
        assert!(
            v1_1_pre == 0 && v1_0_pre >= v1_1_pre,
            "V1_1 pre-onset guard eliminates pre-onset window smear on identical audio (v1_0={v1_0_pre}, v1_1={v1_1_pre})"
        );

        // 2. Priority 2(a): Multi-pitch simultaneous triad (C4 + E4 + G4) passes without octave folding,
        // while octave-corrupted triad (G5 instead of G4) fails!
        let mut triad_good = vec![0.0_f32; rate as usize * 2];
        let mut triad_oct_bad = vec![0.0_f32; rate as usize * 2];
        let ts = (0.25 * fs) as usize;
        let te = (1.05 * fs) as usize;
        for i in 0..(te - ts) {
            let lt = i as f64 / fs;
            let env = (lt / 0.010).min(1.0) * (((te - ts - i) as f64) / (0.015 * fs)).min(1.0);
            let voice = |f0: f64| {
                (TAU * f0 * lt).sin()
                    + 0.42 * (TAU * 2.0 * f0 * lt).sin()
                    + 0.20 * (TAU * 3.0 * f0 * lt).sin()
            };
            triad_good[ts + i] =
                (0.14 * env * (voice(261.63) + voice(329.63) + voice(392.00))) as f32;
            triad_oct_bad[ts + i] =
                (0.14 * env * (voice(261.63) + voice(329.63) + voice(784.00))) as f32;
        }
        let exp_triad = [
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.25,
                offset_s: 1.05,
                hz: Some(261.63),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.25,
                offset_s: 1.05,
                hz: Some(329.63),
            },
            ExpectedEvent {
                kind: "pitched".to_string(),
                onset_s: 0.25,
                offset_s: 1.05,
                hz: Some(392.00),
            },
        ];
        let exp_refs: Vec<&ExpectedEvent> = exp_triad.iter().collect();
        let mp_good_frames =
            estimate_multi_pitch_frames(&triad_good, rate, SourceAnalysisCapability::GuitarPitched);
        let mono_good_frames = compute_audio_pitch_frames(&triad_good, rate);
        let (mp_good, _) = evaluate_multi_pitch_and_mismatch_table(
            "triad_good",
            ScorerVersion::V2_0MultiPitchAndContour,
            &exp_refs,
            &mono_good_frames,
            &mp_good_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert_eq!(mp_good.multi_pitch_recall, Some(1.0));
        assert_eq!(mp_good.multi_pitch_precision, Some(1.0));
        assert_eq!(mp_good.polyphonic_overlap_matched_count, 3);

        let mp_bad_frames = estimate_multi_pitch_frames(
            &triad_oct_bad,
            rate,
            SourceAnalysisCapability::GuitarPitched,
        );
        let mono_bad_frames = compute_audio_pitch_frames(&triad_oct_bad, rate);
        let (mp_bad, bad_tbl) = evaluate_multi_pitch_and_mismatch_table(
            "triad_oct_bad",
            ScorerVersion::V2_0MultiPitchAndContour,
            &exp_refs,
            &mono_bad_frames,
            &mp_bad_frames,
            &criteria.musical_targets.pitched_notes,
        );
        assert!(
            mp_bad.multi_pitch_recall.unwrap() < 0.75,
            "Octave-shifted voice in triad must NOT match without octave folding: {:?}",
            mp_bad
        );
        assert!(!bad_tbl.unmatched_detected_notes.is_empty());

        // 3. Priority 2(b): Contour evaluator preserves expressive bend/vibrato velocity correlation
        let mut ref_bend = vec![0.0_f32; rate as usize * 2];
        let mut dry_faithful = vec![0.0_f32; rate as usize * 2];
        let mut dry_flattened = vec![0.0_f32; rate as usize * 2];
        let mut ph_ref = 0.0_f64;
        let mut ph_faith = 0.0_f64;
        for i in 0..(te - ts) {
            let lt = i as f64 / fs;
            let frac = i as f64 / (te - ts) as f64;
            let cents_expr = 160.0 * frac + 22.0 * (TAU * 5.5 * lt).sin();
            let hz_ref = 220.0 * 2.0_f64.powf(cents_expr / 1200.0);
            let hz_faith = 220.0 * 2.0_f64.powf((cents_expr + 2.0) / 1200.0);
            ph_ref += TAU * hz_ref / fs;
            ph_faith += TAU * hz_faith / fs;
            ref_bend[ts + i] = (0.28 * (ph_ref.sin() + 0.35 * (2.0 * ph_ref).sin())) as f32;
            dry_faithful[ts + i] = (0.28 * (ph_faith.sin() + 0.35 * (2.0 * ph_faith).sin())) as f32;
            dry_flattened[ts + i] =
                (0.28 * ((TAU * 220.0 * lt).sin() + 0.35 * (TAU * 440.0 * lt).sin())) as f32;
        }
        let cont_good = evaluate_reference_vs_dry_contour(
            &ref_bend,
            &dry_faithful,
            rate,
            SourceAnalysisCapability::GuitarPitched,
        );
        let cont_flat = evaluate_reference_vs_dry_contour(
            &ref_bend,
            &dry_flattened,
            rate,
            SourceAnalysisCapability::GuitarPitched,
        );
        assert!(
            cont_good.pitch_velocity_correlation.unwrap_or(0.0) > 0.85,
            "Faithful bend+vibrato must have high velocity correlation, got {:?}",
            cont_good.pitch_velocity_correlation
        );
        assert!(
            cont_flat.pitch_velocity_correlation.unwrap_or(1.0) < 0.15,
            "Flattened/quantized pitch must fail velocity correlation, got {:?}",
            cont_flat.pitch_velocity_correlation
        );

        // 4. Priority 2(c): Physical resonance vs false excitation separation
        let mut ref_ring = vec![0.0_f32; rate as usize * 2];
        let mut dry_resonance_only = vec![0.0_f32; rate as usize * 2];
        let mut dry_with_false_blip = vec![0.0_f32; rate as usize * 2];
        let n_on = (0.20 * fs) as usize;
        let n_nom_off = (0.70 * fs) as usize;
        let n_tail_end = (1.25 * fs) as usize;
        for i in n_on..n_tail_end {
            let lt = (i - n_on) as f64 / fs;
            let env = if i < n_nom_off {
                0.30 * (-lt / 0.65).exp()
            } else {
                let tail_t = (i - n_nom_off) as f64 / fs;
                0.30 * (-0.50 / 0.65_f64).exp() * (-tail_t / 0.22).exp()
            };
            let s = (env * ((TAU * 220.0 * lt).sin() + 0.30 * (TAU * 440.0 * lt).sin())) as f32;
            ref_ring[i] = s;
            dry_resonance_only[i] = s;
            dry_with_false_blip[i] = s;
        }
        let bs = (1.45 * fs) as usize;
        let be = (1.75 * fs) as usize;
        for (i, slot) in dry_with_false_blip[bs..be].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            *slot = (0.24 * (TAU * 370.0 * lt).sin()) as f32;
        }
        let exp_single = [ExpectedEvent {
            kind: "pitched".to_string(),
            onset_s: 0.20,
            offset_s: 0.70,
            hz: Some(220.0),
        }];
        let exp_single_refs: Vec<&ExpectedEvent> = exp_single.iter().collect();

        let res_clean_mono = compute_audio_pitch_frames(&dry_resonance_only, rate);
        let res_clean_mp = estimate_multi_pitch_frames(
            &dry_resonance_only,
            rate,
            SourceAnalysisCapability::GuitarPitched,
        );
        let rep_clean = evaluate_resonance_vs_false_excitation(
            &exp_single_refs,
            &ref_ring,
            &dry_resonance_only,
            rate,
            SourceAnalysisCapability::GuitarPitched,
            &res_clean_mono,
            &res_clean_mp,
        );
        assert!(
            rep_clean.physical_resonance_frames > 0 && rep_clean.false_excitation_frames == 0,
            "Causal decaying post-offset tail must classify as physical resonance with 0 false excitation: {:?}",
            rep_clean
        );

        let res_blip_mono = compute_audio_pitch_frames(&dry_with_false_blip, rate);
        let res_blip_mp = estimate_multi_pitch_frames(
            &dry_with_false_blip,
            rate,
            SourceAnalysisCapability::GuitarPitched,
        );
        let rep_blip = evaluate_resonance_vs_false_excitation(
            &exp_single_refs,
            &ref_ring,
            &dry_with_false_blip,
            rate,
            SourceAnalysisCapability::GuitarPitched,
            &res_blip_mono,
            &res_blip_mp,
        );
        assert!(
            rep_blip.false_excitation_frames >= 15 && rep_blip.silent_hallucination_frames >= 15,
            "Spurious post-offset blip must classify as false excitation: {:?}",
            rep_blip
        );
    }

    #[test]
    fn priority3_pitch_coverage_separates_conditional_accuracy_from_total_coverage_and_handles_silence(
    ) {
        let mut ref_frames = Vec::new();
        let mut rec_frames = Vec::new();
        for i in 0..150usize {
            let t = i as f64 * 0.010;
            let r = if i < 100 { Some(440.0) } else { None };
            let d = if i < 40 {
                Some(440.0)
            } else if (110..115).contains(&i) {
                Some(330.0)
            } else {
                None
            };
            ref_frames.push((t, r));
            rec_frames.push((t, d));
        }
        let cov = evaluate_pitch_coverage_from_frames(&ref_frames, &rec_frames, 50.0);
        assert_eq!(cov.total_frames, 150);
        assert_eq!(cov.reference_voiced_frames, 100);
        assert_eq!(cov.reconstructed_voiced_frames, 45);
        assert_eq!(cov.jointly_voiced_frames, 40);
        assert_eq!(cov.correct_jointly_voiced_frames, 40);
        assert_eq!(cov.missed_reference_voicing, 60);
        assert_eq!(cov.false_reconstructed_voicing, 5);
        assert_eq!(cov.conditional_pitch_accuracy, Some(1.0));
        assert_eq!(cov.correct_reference_pitch_coverage, Some(0.40));
        assert_eq!(
            cov.correct_reference_pitch_coverage,
            Some(cov.correct_jointly_voiced_frames as f64 / cov.reference_voiced_frames as f64)
        );
        assert_eq!(cov.missed_reference_voicing_rate, Some(0.60));
        assert_eq!(cov.false_reconstructed_voicing_rate, Some(5.0 / 50.0));

        let silent_ref: Vec<(f64, Option<f64>)> =
            (0..50).map(|i| (i as f64 * 0.01, None)).collect();
        let hallucinated_rec: Vec<(f64, Option<f64>)> = (0..50)
            .map(|i| (i as f64 * 0.01, if i < 3 { Some(220.0) } else { None }))
            .collect();
        let cov_sil = evaluate_pitch_coverage_from_frames(&silent_ref, &hallucinated_rec, 50.0);
        assert_eq!(cov_sil.reference_voiced_frames, 0);
        assert_eq!(cov_sil.reconstructed_voiced_frames, 3);
        assert_eq!(cov_sil.jointly_voiced_frames, 0);
        assert_eq!(cov_sil.correct_jointly_voiced_frames, 0);
        assert_eq!(cov_sil.missed_reference_voicing, 0);
        assert_eq!(cov_sil.false_reconstructed_voicing, 3);
        assert_eq!(cov_sil.conditional_pitch_accuracy, None);
        assert_eq!(cov_sil.correct_reference_pitch_coverage, None);
        assert_eq!(cov_sil.missed_reference_voicing_rate, None);
        assert_eq!(cov_sil.false_reconstructed_voicing_rate, Some(3.0 / 50.0));
    }

    #[test]
    fn estimate_multi_pitch_frames_ignores_nan_frames_without_panic() {
        let mut sig = vec![0.25_f32; 8_192];
        sig[500] = f32::NAN;
        let frames =
            estimate_multi_pitch_frames(&sig, 48_000, SourceAnalysisCapability::GuitarPitched);
        assert!(!frames.is_empty());
        assert!(frames
            .iter()
            .all(|(t, f0s)| t.is_finite() && f0s.iter().all(|f| f.is_finite())));
        assert!(estimate_multi_pitch_frames(
            &[0.25; 512],
            20,
            SourceAnalysisCapability::GuitarPitched,
        )
        .iter()
        .all(|(t, f0s)| t.is_finite() && f0s.iter().all(|f| f.is_finite())));
    }
}
