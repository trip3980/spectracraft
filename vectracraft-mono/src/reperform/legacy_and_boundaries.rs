// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Boundary evidence auditing, subharmonic restoration, and legacy guitar analyzer spoke.
use super::*;

impl Performance {
    pub fn boundary_evidence(&self, source: &[f32], rate: u32) -> Result<Vec<BoundaryEvidence>> {
        self.validate_source(source, rate)?;
        let mut rows = Vec::new();
        for note in &self.notes {
            for (i, pair) in note.hz.windows(2).enumerate() {
                if !pair[0].is_finite() || !pair[1].is_finite() || pair[0] <= 0.0 || pair[1] <= 0.0
                {
                    continue;
                }
                if (1200. * (pair[1] / pair[0]).log2()).abs() > 300. {
                    let t = note.start + (i + 1) as f64 * self.hop_s;
                    rows.push(BoundaryEvidence {
                        time_s: t,
                        from_hz: pair[0],
                        to_hz: pair[1],
                        before_audio_hz: contour(source, rate, t - 0.023),
                        after_audio_hz: contour(source, rate, t + 0.022),
                    });
                }
            }
        }
        Ok(rows)
    }
    fn validate_source(&self, source: &[f32], rate: u32) -> Result<()> {
        if rate != self.rate
            || source.len() != self.samples
            || source.iter().any(|v| !v.is_finite() || v.abs() > 4.)
        {
            return Err("Boundary evidence must match the cue source rate and length".into());
        }
        self.synthesize_dry()?;
        Ok(())
    }
    pub fn patch_boundaries(
        &self,
        source: &[f32],
        rate: u32,
        patches: &[BoundaryPatch],
    ) -> Result<Self> {
        self.validate_source(source, rate)?;
        let mut candidate = self.clone();
        for patch in patches {
            if !patch.start_s.is_finite()
                || !patch.end_s.is_finite()
                || patch.start_s < 0.
                || patch.end_s <= patch.start_s
                || !(180. ..1200.).contains(&patch.approximate_hz)
            {
                return Err("Invalid explicit boundary patch".into());
            }
            let start = (patch.start_s / self.hop_s).round_ties_even() as usize;
            let end = (patch.end_s / self.hop_s).round_ties_even() as usize;
            if start >= end {
                return Err("Boundary patch is shorter than one cue frame".into());
            }
            let note = candidate
                .notes
                .iter_mut()
                .find(|n| {
                    let offset = (n.start / self.hop_s).round_ties_even() as usize;
                    offset <= start && offset + n.hz.len() > end
                })
                .ok_or("Patch must fit one event and retain a following pitch anchor")?;
            let offset = (note.start / self.hop_s).round_ties_even() as usize;
            let peaks = local_peaks(source, rate, patch.end_s + 0.020, 0.015)?;
            let max = peaks.iter().map(|p| p.1).fold(0., f64::max);
            let mut support = Vec::new();
            for h in 1..=3 {
                let target = h as f64 * patch.approximate_hz;
                if let Some(&(hz, amp)) = peaks
                    .iter()
                    .find(|&&(hz, _)| (hz - target).abs() < target * 0.025)
                {
                    if amp > max * 0.014 {
                        support.push(hz / h as f64);
                    }
                }
            }
            if support.len() < 2 {
                return Err(
                    "Boundary correction needs two independently supported harmonics".into(),
                );
            }
            let target = crate::dsp::median(&support);
            if (1200. * (target / note.hz[end - offset]).log2()).abs() >= 65. {
                return Err(
                    "Boundary correction disagrees with the following stable anchor".into(),
                );
            }
            note.hz[start - offset..end - offset].fill(target);
        }
        Ok(candidate)
    }
}

impl Performance {
    /// Re-evaluate only explicitly selected subharmonic-drop ranges. A range is
    /// untouched unless every selected cue is below 65% of its preceding anchor.
    pub fn restore_subharmonic_ranges(
        &self,
        source: &[f32],
        rate: u32,
        ranges: &[[f64; 2]],
    ) -> Result<Self> {
        self.validate_source(source, rate)?;
        let mut out = self.clone();
        for range in ranges {
            if range.iter().any(|v| !v.is_finite() || *v < 0.) || range[1] <= range[0] {
                return Err("Invalid restoration range".into());
            }
            let start = (range[0] / self.hop_s).round_ties_even() as usize;
            let end = (range[1] / self.hop_s).round_ties_even() as usize;
            for note in &mut out.notes {
                let offset = (note.start / self.hop_s).round_ties_even() as usize;
                if start <= offset || end >= offset + note.hz.len() {
                    continue;
                }
                let a = start - offset;
                let b = end - offset;
                if note.hz[a..b].iter().all(|v| *v < 0.65 * note.hz[a - 1]) {
                    let hz = (start..end)
                        .map(|i| {
                            contour(source, rate, i as f64 * self.hop_s)
                                .ok_or("No supported source contour in selected restoration range")
                        })
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    note.hz[a..b].copy_from_slice(&hz);
                }
            }
        }
        Ok(out)
    }
}

/// Compatibility analysis for the retired 48 kHz guitar experiment. The native
/// general guitar analyzer remains available separately; this preserves its
/// original threshold/segmentation recipe for audit and editable cue handoff.
pub fn analyze_guitar_legacy(input: &[f32], rate: u32) -> Result<Performance> {
    if rate != 48000
        || input.is_empty()
        || input.len() > 48000 * 90
        || input.iter().any(|v| !v.is_finite() || v.abs() > 4.0)
    {
        return Err("Legacy guitar profile expects finite 48 kHz mono within [-4, 4]".into());
    }
    fn i0(x: f64) -> f64 {
        let mut sum = 1.;
        let mut term = 1.;
        for k in 1..40 {
            term *= x * x / (4. * (k * k) as f64);
            sum += term;
            if term < sum * 1e-16 {
                break;
            }
        }
        sum
    }
    let mut fir: Vec<_> = (-40..=40)
        .map(|i: i32| {
            let t = i as f64;
            let sinc = if i == 0 {
                0.25
            } else {
                (PI * t * 0.25).sin() / (PI * t)
            };
            sinc * i0(5. * (1. - (t / 40.).powi(2)).max(0.).sqrt()) / i0(5.)
        })
        .collect();
    let sum: f64 = fir.iter().sum();
    for v in &mut fir {
        *v /= sum;
    }
    let mut s: Vec<_> = (0..input.len().div_ceil(4))
        .map(|i| {
            (-40..=40)
                .filter_map(|k| {
                    let at = i as isize * 4 + k;
                    (at >= 0)
                        .then(|| {
                            input
                                .get(at as usize)
                                .map(|v| *v as f64 * fir[(k + 40) as usize])
                        })
                        .flatten()
                })
                .sum::<f64>()
        })
        .collect();
    // Bilinear second-order Butterworth highpass, cutoff 215 Hz at 12 kHz.
    let k = (PI * 215. / 12000.).tan();
    let a0 = 1. + 2_f64.sqrt() * k + k * k;
    let b = [1. / a0, -2. / a0, 1. / a0];
    let a = [
        1.,
        2. * (k * k - 1.) / a0,
        (1. - 2_f64.sqrt() * k + k * k) / a0,
    ];
    let (mut z1, mut z2) = (0., 0.);
    for v in &mut s {
        let x = *v;
        let y = b[0] * x + z1;
        z1 = b[1] * x - a[1] * y + z2;
        z2 = b[2] * x - a[2] * y;
        if z1.abs() < 1.0e-15 {
            z1 = 0.0;
        }
        if z2.abs() < 1.0e-15 {
            z2 = 0.0;
        }
        *v = y;
    }
    let n = s.len().div_ceil(60);
    let mut levels = Vec::new();
    let mut pitch = vec![0.; n];
    let mut confidence = vec![0.; n];
    for frame in 0..n {
        let mut q: Vec<_> = (0..480)
            .map(|i| {
                (frame * 60 + i)
                    .checked_sub(240)
                    .and_then(|j| s.get(j))
                    .copied()
                    .unwrap_or(0.)
            })
            .collect();
        let mean = q.iter().sum::<f64>() / 480.;
        for v in &mut q {
            *v -= mean;
        }
        levels.push(dsp::rms(&q[180..300]));
        let score: Vec<_> = (0..111)
            .map(|lag| {
                let left = &q[..480 - lag];
                let right = &q[lag..];
                2. * left.iter().zip(right).map(|(a, b)| a * b).sum::<f64>()
                    / (left.iter().chain(right).map(|v| v * v).sum::<f64>()).max(1e-12)
            })
            .collect();
        let good: Vec<_> = dsp::peaks(&score)
            .into_iter()
            .filter(|&k| (10..=105).contains(&k) && score[k] > 0.56)
            .collect();
        let best = good.iter().map(|&k| score[k]).fold(0., f64::max);
        if let Some(&k) = good.iter().find(|&&k| score[k] > 0.56_f64.max(0.87 * best)) {
            let (a, b, c) = (score[k - 1], score[k], score[k + 1]);
            let lag = k as f64
                + if (a - 2. * b + c).abs() > 1e-8 {
                    0.5 * (a - c) / (a - 2. * b + c)
                } else {
                    0.
                };
            pitch[frame] = 12000. / lag;
            confidence[frame] = b;
        }
    }
    let floor = (levels.iter().copied().fold(0., f64::max) * 0.064).max(0.015);
    let mut mask: Vec<_> = (0..n)
        .map(|i| levels[i] > floor && confidence[i] > 0.57)
        .collect();
    let good: Vec<_> = (0..n).filter(|&i| mask[i]).collect();
    if good.is_empty() {
        return Ok(Performance {
            rate,
            samples: input.len(),
            hop_s: 0.005,
            notes: vec![],
            frame_evidence: vec![],
            voice_track: None,
            analysis_capability: Some(SourceAnalysisCapability::GuitarPitched),
        });
    }
    let mut base = vec![0.; n];
    let mut at = 0;
    for (i, slot) in base.iter_mut().enumerate() {
        while at + 1 < good.len() && good[at + 1] < i {
            at += 1;
        }
        let a = good[at];
        let b = good[(at + 1).min(good.len() - 1)];
        let last_good = good.last().copied().unwrap_or(good[0]);
        let val = if i <= good[0] {
            pitch[good[0]]
        } else if i >= last_good {
            pitch[last_good]
        } else {
            pitch[a] + (pitch[b] - pitch[a]) * (i - a) as f64 / (b - a) as f64
        };
        *slot = val.clamp(120., 1240.);
    }
    let reflect = |i: isize| {
        let k = i.rem_euclid(2 * n as isize);
        if k < n as isize {
            k as usize
        } else {
            2 * n - 1 - k as usize
        }
    };
    let previous = base.clone();
    for i in 0..n {
        base[i] = dsp::median(
            &(-2..=2)
                .map(|d| previous[reflect(i as isize + d)])
                .collect::<Vec<_>>(),
        );
    }
    let old = mask.clone();
    for i in 0..n {
        mask[i] = (-4..=4).filter(|&d| old[reflect(i as isize + d)]).count() >= 5;
    }
    let db: Vec<_> = levels.iter().map(|v| 20. * v.max(1e-5).log10()).collect();
    let kernel: Vec<_> = (-9..=9)
        .map(|k| (-(k * k) as f64 / (2. * 2.2 * 2.2)).exp())
        .collect();
    let sum: f64 = kernel.iter().sum();
    let smooth: Vec<_> = (0..n)
        .map(|i| {
            (-9..=9)
                .zip(&kernel)
                .map(|(d, w)| db[reflect(i as isize + d)] * w)
                .sum::<f64>()
                / sum
        })
        .collect();
    let delta: Vec<_> = (0..n)
        .map(|i| smooth[i] - smooth[i.saturating_sub(7)])
        .collect();
    let mut attacks: Vec<_> = dsp::peaks(&delta)
        .into_iter()
        .filter(|&i| delta[i] >= 5.1)
        .collect();
    attacks.sort_by(|&a, &b| delta[b].total_cmp(&delta[a]));
    let mut selected = Vec::new();
    for a in attacks {
        if selected.iter().all(|&b: &usize| a.abs_diff(b) >= 17) {
            selected.push(a);
        }
    }
    let mut bounds = Vec::new();
    let mut begin = None;
    for (i, &active) in mask.iter().enumerate() {
        if active {
            begin.get_or_insert(i);
        } else if let Some(a) = begin.take() {
            bounds.push((a, i));
        }
    }
    if let Some(a) = begin.take() {
        bounds.push((a, n));
    }
    let mut candidates: std::collections::BTreeSet<_> = bounds
        .iter()
        .filter(|(a, b)| b - a >= 10)
        .map(|(a, _)| *a)
        .collect();
    for a in selected {
        if mask[a] && delta[a] > 5.1 {
            candidates.insert(a);
        }
    }
    let cents: Vec<_> = base.iter().map(|v| 1200. * v.log2()).collect();
    for i in 8..n.saturating_sub(8) {
        if mask[i]
            && (dsp::median(&cents[i + 2..i + 7]) - dsp::median(&cents[i - 7..i - 2])).abs() > 105.
            && (dsp::median(&cents[i + 2..i + 5]) - dsp::median(&cents[i + 5..i + 8])).abs() < 42.
            && (cents[i + 2] - cents[i - 2]).abs() > 93.
            && !candidates.iter().any(|&j| i.abs_diff(j) < 13)
        {
            candidates.insert(i);
        }
    }
    let mut notes: Vec<Note> = Vec::new();
    for (lo, hi) in bounds {
        if hi - lo < 10 {
            continue;
        }
        let mut cuts = vec![lo];
        for &j in &candidates {
            if j >= lo + 14
                && j < hi - 10
                && cuts.last().is_some_and(|&last_cut| j - last_cut >= 14)
            {
                cuts.push(j);
            }
        }
        cuts.push(hi);
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut levels_sorted = levels[a..b].to_vec();
            levels_sorted.sort_by(f64::total_cmp);
            let accent = (dsp::interp(&levels_sorted, (levels_sorted.len() - 1) as f64 * 0.73)
                * 1e5)
                .round_ties_even()
                / 1e5;
            let mut c = cents[a..b].to_vec();
            let med: Vec<_> = (0..c.len())
                .map(|i| {
                    dsp::median(
                        &(-6..=6)
                            .map(|d| c[(i as isize + d).clamp(0, c.len() as isize - 1) as usize])
                            .collect::<Vec<_>>(),
                    )
                })
                .collect();
            let valid: Vec<_> = (0..c.len())
                .filter(|&i| (c[i] - med[i]).abs() <= 115.)
                .collect();
            if valid.len() >= 2 {
                let old = c.clone();
                let mut j = 0;
                for (i, slot) in c.iter_mut().enumerate() {
                    while j + 1 < valid.len() && valid[j + 1] < i {
                        j += 1;
                    }
                    let left = valid[j];
                    let right = valid[(j + 1).min(valid.len() - 1)];
                    let last_valid = valid.last().copied().unwrap_or(valid[0]);
                    *slot = if i <= valid[0] {
                        old[valid[0]]
                    } else if i >= last_valid {
                        old[last_valid]
                    } else {
                        old[left]
                            + (old[right] - old[left]) * (i - left) as f64 / (right - left) as f64
                    };
                }
            }
            let hz: Vec<_> = c
                .into_iter()
                .map(|v| (2_f64.powf(v / 1200.) * 1000.).round_ties_even() / 1000.)
                .collect();
            let duration_s = input.len() as f64 / f64::from(rate);
            let start_s = (a as f64 / 200.).min(duration_s);
            let end_s = (b as f64 / 200.).min(duration_s);
            if end_s <= start_s {
                continue;
            }
            if let Some(prev) = notes.last_mut() {
                if prev.end == start_s {
                    if let Some(&prev_last_hz) = prev.hz.last() {
                        let d = (1200. * (hz[0] / prev_last_hz).log2()).abs();
                        let slope = (1200. * (hz[0] / hz[12.min(hz.len() - 1)]).log2())
                            .abs()
                            .max(
                                (1200.
                                    * (prev_last_hz
                                        / prev.hz[prev.hz.len() - 12.min(prev.hz.len())])
                                    .log2())
                                .abs(),
                            );
                        if d < 48. && (delta[a] < 8. || (slope > 45. && delta[a] < 11.)) {
                            prev.end = end_s;
                            prev.hz.extend(hz);
                            prev.level_steps.extend(vec![accent; b - a]);
                            continue;
                        }
                    }
                }
            }
            notes.push(Note {
                string_id: None,
                re_picks: None,
                start: start_s,
                end: end_s,
                hz,
                level_steps: vec![accent; b - a],
                _accent: Some(accent),
                shape: Default::default(),
            });
        }
    }
    Ok(Performance {
        rate,
        samples: input.len(),
        hop_s: 0.005,
        notes,
        frame_evidence: vec![],
        voice_track: None,
        analysis_capability: Some(SourceAnalysisCapability::GuitarPitched),
    })
}
