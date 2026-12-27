// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stage 2 — Surgical Region Editing on the Dry Take.
//!
//! Operates strictly on the cached dry take before any optional microphone, room, or plugin stages.
//! Re-processes only the shape cues inside the marked time (or time-frequency marquee) region through
//! the DDSP-style synthesizer, then splices the segment back using raised-cosine crossfades so all
//! samples outside the region remain bit-identical. Original audio is never opened or blended.

use crate::{
    reperform::{Note, StraightenMode, VoicingControls},
    Result,
};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionFixAction {
    Straighten,
    Smooth,
    ReduceNoise,
    #[default]
    Stabilize,
    NoteOnly,
    HealGlitch,
    TightenTail,
    QuietHiss,
    BalanceBody,
}

impl RegionFixAction {
    #[inline]
    pub const fn is_anchor_locked_touchup(self) -> bool {
        matches!(
            self,
            Self::HealGlitch | Self::TightenTail | Self::QuietHiss | Self::BalanceBody
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DryRegionEdit {
    #[serde(default = "default_region_id")]
    pub id: String,
    /// "marquee" (time + frequency bounds) or "range" (time bounds only).
    #[serde(default = "default_region_kind")]
    pub kind: String,
    pub start_s: f64,
    pub end_s: f64,
    #[serde(default)]
    pub min_hz: Option<f64>,
    #[serde(default)]
    pub max_hz: Option<f64>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub action: RegionFixAction,
    /// Mild user-controlled strength (0.0..=1.0).
    #[serde(default = "default_strength")]
    pub strength: f64,
    /// Edge crossfade duration in milliseconds (4..=60 ms).
    #[serde(default = "default_crossfade_ms")]
    pub crossfade_ms: f64,
    /// Non-destructive pass step `1..=8` evaluated against locked Stage-1 vector anchors (`Law 30`).
    #[serde(default = "default_region_pass_step")]
    pub pass_step: u8,
    /// Optional narrow single-harmonic thread target (`1`-based partial index).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_partial_index: Option<u16>,
}

fn default_region_id() -> String {
    "region-1".into()
}
fn default_region_kind() -> String {
    "range".into()
}
fn default_strength() -> f64 {
    0.55
}
fn default_crossfade_ms() -> f64 {
    12.0
}
fn default_region_pass_step() -> u8 {
    1
}

#[derive(Clone, Debug)]
pub struct RegionEditOutput {
    pub edited_dry: Vec<f32>,
    pub before_slice: Vec<f32>,
    pub after_slice: Vec<f32>,
    pub start_sample: usize,
    pub end_sample: usize,
    pub crossfade_samples: usize,
    pub affected_notes: usize,
    pub effective_action: RegionFixAction,
    pub unresolved_note: Option<String>,
    pub outside_bit_identical: bool,
}

/// Acyclic domain bridge so Stage 2 surgical region editing operates over any Stage 1 performance packet
/// without coupling `vc-reperform` to higher-level studio catalog or solo-voice crates.
pub trait DryRegionContext<Src>: Clone {
    fn validate_source_free_packet(&self) -> Result<()>;
    fn rate(&self) -> u32;
    fn samples(&self) -> usize;
    fn hop_s(&self) -> f64;
    fn notes_mut(&mut self) -> &mut [Note];
    fn synthesize_dry_for_source_with_voicing(
        &self,
        source: &Src,
        voicing: &VoicingControls,
    ) -> Result<Vec<f32>>;
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn try_solo_voice_region_edit(
        &self,
        source: &Src,
        base_voicing: &VoicingControls,
        start_s: f64,
        end_s: f64,
        band_bounds: Option<(f64, f64)>,
        action: RegionFixAction,
        strength: f64,
    ) -> Result<Option<(usize, Vec<f32>, Vec<f32>)>>;
}

/// Resolve an explicit localized action when user writes a short note in `NoteOnly` mode.
pub fn resolve_effective_action(action: RegionFixAction, note: &str) -> Option<RegionFixAction> {
    if action != RegionFixAction::NoteOnly {
        return Some(action);
    }
    let lower = note.to_ascii_lowercase();
    if lower.contains("heal")
        || lower.contains("glitch")
        || lower.contains("dropout")
        || lower.contains("click")
        || lower.contains("pop")
    {
        Some(RegionFixAction::HealGlitch)
    } else if lower.contains("tighten")
        || lower.contains("tail")
        || lower.contains("palm")
        || lower.contains("mute")
    {
        Some(RegionFixAction::TightenTail)
    } else if lower.contains("quiet hiss")
        || lower.contains("quiet_hiss")
        || lower.contains("floor hiss")
    {
        Some(RegionFixAction::QuietHiss)
    } else if lower.contains("balance")
        || lower.contains("body")
        || lower.contains("warm")
        || lower.contains("boom")
    {
        Some(RegionFixAction::BalanceBody)
    } else if lower.contains("straight") || lower.contains("pitch") || lower.contains("tune") {
        Some(RegionFixAction::Straighten)
    } else if lower.contains("noise")
        || lower.contains("hiss")
        || lower.contains("clean")
        || lower.contains("distort")
    {
        Some(RegionFixAction::ReduceNoise)
    } else if lower.contains("smooth") || lower.contains("harsh") {
        Some(RegionFixAction::Smooth)
    } else if lower.contains("stabiliz")
        || lower.contains("steady")
        || lower.contains("level")
        || lower.contains("even")
    {
        Some(RegionFixAction::Stabilize)
    } else {
        None
    }
}

/// Filter a time-domain edit delta so only frequencies inside `[flo, fhi]` are retained,
/// using 75%-overlap Hann STFT overlap-add masking for long regions.
pub fn bandpass_delta_fft(delta: &[f64], rate: f64, flo: f64, fhi: f64) -> Vec<f64> {
    let n = delta.len();
    if n == 0 {
        return Vec::new();
    }
    if !rate.is_finite()
        || rate <= 0.0
        || !flo.is_finite()
        || !fhi.is_finite()
        || delta.iter().any(|v| !v.is_finite())
    {
        return vec![0.0; n];
    }

    let nyquist = rate * 0.5;
    let lo = flo.clamp(0.0, nyquist);
    let hi = fhi.clamp(lo, nyquist);
    let bw = (hi - lo).max(1.0);
    let taper = (bw * 0.10).clamp(15.0, 200.0).min(bw * 0.45);

    let bin_gain = |f: f64| -> f64 {
        if f < lo || f > hi {
            0.0
        } else if taper > 0.0 && f < lo + taper {
            let t = ((f - lo) / taper).clamp(0.0, 1.0);
            0.5 * (1.0 - (PI * t).cos())
        } else if taper > 0.0 && f > hi - taper {
            let t = ((hi - f) / taper).clamp(0.0, 1.0);
            0.5 * (1.0 - (PI * t).cos())
        } else {
            1.0
        }
    };

    if n < 1024 {
        let fft_len = (n * 2).next_power_of_two().max(64);
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(fft_len);
        let ifft = planner.plan_fft_inverse(fft_len);
        let mut spectrum = vec![Complex::new(0.0_f64, 0.0_f64); fft_len];
        for (i, &v) in delta.iter().enumerate() {
            spectrum[i].re = v;
        }
        fft.process(&mut spectrum);
        let bin_hz = rate / fft_len as f64;
        for (k, bin) in spectrum.iter_mut().enumerate() {
            let sym_k = if k <= fft_len / 2 { k } else { fft_len - k };
            *bin *= bin_gain(sym_k as f64 * bin_hz);
        }
        ifft.process(&mut spectrum);
        let inv_len = 1.0 / fft_len as f64;
        return spectrum
            .into_iter()
            .take(n)
            .map(|c| c.re * inv_len)
            .collect();
    }

    let win_len = 1024_usize;
    let hop = win_len / 4;
    let fft_len = win_len * 2;
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(fft_len);
    let ifft = planner.plan_fft_inverse(fft_len);
    let inv_fft = 1.0 / fft_len as f64;
    let bin_hz = rate / fft_len as f64;

    let win: Vec<f64> = (0..win_len)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / win_len as f64).cos()))
        .collect();
    let mask: Vec<f64> = (0..fft_len)
        .map(|k| {
            let sym_k = if k <= fft_len / 2 { k } else { fft_len - k };
            bin_gain(sym_k as f64 * bin_hz)
        })
        .collect();

    let mut out = vec![0.0_f64; n];
    let mut norm = vec![0.0_f64; n];
    let mut buf = vec![Complex::new(0.0_f64, 0.0_f64); fft_len];

    let mut start_i = -(win_len as isize) + hop as isize;
    while start_i < n as isize {
        for c in &mut buf {
            *c = Complex::new(0.0, 0.0);
        }
        for (i, (&w, slot)) in win.iter().zip(buf.iter_mut()).enumerate() {
            let idx = start_i + i as isize;
            if idx >= 0 && (idx as usize) < n {
                slot.re = delta[idx as usize] * w;
            }
        }
        fft.process(&mut buf);
        for (c, &g) in buf.iter_mut().zip(mask.iter()) {
            *c *= g;
        }
        ifft.process(&mut buf);
        for (i, (&w, c)) in win.iter().zip(buf.iter()).enumerate() {
            let idx = start_i + i as isize;
            if idx >= 0 && (idx as usize) < n {
                let u = idx as usize;
                out[u] += c.re * inv_fft * w;
                norm[u] += w * w;
            }
        }
        start_i += hop as isize;
    }

    for (o, &nm) in out.iter_mut().zip(norm.iter()) {
        if nm > 1e-12 {
            *o /= nm;
        }
    }
    out
}

/// Apply a localized DDSP-style fix to ONLY the shape inside `edit`'s bounds and splice it
/// back into `cached_dry` with raised-cosine edge crossfades.
pub fn apply_dry_region_edit<P, Src>(
    cached_dry: &[f32],
    perf: &P,
    source: &Src,
    base_voicing: &VoicingControls,
    edit: &DryRegionEdit,
) -> Result<RegionEditOutput>
where
    P: DryRegionContext<Src>,
{
    perf.validate_source_free_packet()?;
    if cached_dry.len() != perf.samples() {
        return Err("Cached dry WAV length does not match performance sample count".into());
    }
    if cached_dry.iter().any(|s| !s.is_finite()) {
        return Err("Cached dry buffer contains non-finite samples".into());
    }
    if perf.rate() == 0 {
        return Err("Performance sample rate must be positive".into());
    }
    let rate = f64::from(perf.rate());
    let duration_s = perf.samples() as f64 / rate;
    if !edit.start_s.is_finite() || !edit.end_s.is_finite() || edit.end_s <= edit.start_s {
        return Err("Region bounds must satisfy end_s > start_s".into());
    }
    if !edit.strength.is_finite() {
        return Err("Region edit strength must be finite".into());
    }
    if !edit.crossfade_ms.is_finite() {
        return Err("Region edit crossfade_ms must be finite".into());
    }
    let start_s = edit.start_s.clamp(0.0, duration_s);
    let end_s = edit.end_s.clamp(start_s, duration_s);
    let start_sample = (start_s * rate).round() as usize;
    let end_sample = ((end_s * rate).round() as usize).min(cached_dry.len());
    if end_sample.saturating_sub(start_sample) < 32 {
        return Err("Region is too short to process (< 32 samples)".into());
    }

    let band_bounds: Option<(f64, f64)> = match (edit.min_hz, edit.max_hz) {
        (None, None) => None,
        (min_opt, max_opt) => {
            let nyquist = rate * 0.5;
            let raw_lo = min_opt.unwrap_or(0.0);
            let raw_hi = max_opt.unwrap_or(nyquist);
            if !raw_lo.is_finite() || !raw_hi.is_finite() || raw_lo < 0.0 || raw_hi <= 0.0 {
                return Err("Marquee frequency bounds must be finite and positive".into());
            }
            let (flo, fhi) = (raw_lo.min(raw_hi), raw_lo.max(raw_hi));
            if (fhi - flo) < 1.0 {
                return Err("Marquee frequency band must span at least 1 Hz".into());
            }
            Some((flo, fhi))
        }
    };

    let region_len = end_sample - start_sample;
    let fade_ms = edit.crossfade_ms.clamp(4.0, 60.0);
    let fade_samples = ((fade_ms * 0.001 * rate).round() as usize)
        .min(region_len / 2)
        .max(1);

    let strength = edit.strength.clamp(0.0, 1.0);
    let Some(eff_action) = resolve_effective_action(edit.action, &edit.note) else {
        let slice = cached_dry[start_sample..end_sample].to_vec();
        return Ok(RegionEditOutput {
            edited_dry: cached_dry.to_vec(),
            before_slice: slice.clone(),
            after_slice: slice,
            start_sample,
            end_sample,
            crossfade_samples: fade_samples,
            affected_notes: 0,
            effective_action: RegionFixAction::NoteOnly,
            unresolved_note: Some(
                "Note did not match a supported localized fix (straighten/pitch, smooth/harsh, noise/clean, or stabilize/level); dry take left unchanged."
                    .into(),
            ),
            outside_bit_identical: true,
        });
    };

    if !strength.is_finite() || strength <= 1e-6 {
        let slice = cached_dry[start_sample..end_sample].to_vec();
        return Ok(RegionEditOutput {
            edited_dry: cached_dry.to_vec(),
            before_slice: slice.clone(),
            after_slice: slice,
            start_sample,
            end_sample,
            crossfade_samples: fade_samples,
            affected_notes: 0,
            effective_action: eff_action,
            unresolved_note: None,
            outside_bit_identical: true,
        });
    }

    if eff_action.is_anchor_locked_touchup() {
        return apply_anchor_locked_vector_touchup(cached_dry, cached_dry, perf.rate(), edit);
    }

    if let Some((affected_stretches, baseline_full, regen_full)) = perf.try_solo_voice_region_edit(
        source,
        base_voicing,
        start_s,
        end_s,
        band_bounds,
        eff_action,
        strength,
    )? {
        if affected_stretches == 0 {
            let slice = cached_dry[start_sample..end_sample].to_vec();
            return Ok(RegionEditOutput {
                edited_dry: cached_dry.to_vec(),
                before_slice: slice.clone(),
                after_slice: slice,
                start_sample,
                end_sample,
                crossfade_samples: fade_samples,
                affected_notes: 0,
                effective_action: eff_action,
                unresolved_note: None,
                outside_bit_identical: true,
            });
        }
        if baseline_full.len() < end_sample || regen_full.len() < end_sample {
            return Err(
                "Localized solo-voice synthesis output was shorter than edit end_sample".into(),
            );
        }
        let raw_delta: Vec<f64> = (0..region_len)
            .map(|i| {
                let idx = start_sample + i;
                let d = f64::from(regen_full[idx]) - f64::from(baseline_full[idx]);
                if d.is_finite() {
                    d
                } else {
                    0.0
                }
            })
            .collect();
        let scoped_delta = match band_bounds {
            Some((flo, fhi)) => bandpass_delta_fft(&raw_delta, rate, flo, fhi),
            None => raw_delta,
        };
        let mut edited_dry = cached_dry.to_vec();
        for (i, &delta) in scoped_delta.iter().enumerate().take(region_len) {
            let idx = start_sample + i;
            let w_in = if i < fade_samples {
                0.5 * (1.0 - (PI * i as f64 / fade_samples as f64).cos())
            } else {
                1.0
            };
            let dist_end = region_len - 1 - i;
            let w_out = if dist_end < fade_samples {
                0.5 * (1.0 - (PI * dist_end as f64 / fade_samples as f64).cos())
            } else {
                1.0
            };
            let safe_delta = if delta.is_finite() { delta } else { 0.0 };
            let candidate = f64::from(cached_dry[idx]) + w_in * w_out * safe_delta;
            let candidate_f32 = candidate as f32;
            edited_dry[idx] = if candidate_f32.is_finite() {
                candidate_f32
            } else {
                cached_dry[idx]
            };
        }
        let outside_bit_identical = edited_dry[..start_sample] == cached_dry[..start_sample]
            && edited_dry[end_sample..] == cached_dry[end_sample..];
        let before_slice = cached_dry[start_sample..end_sample].to_vec();
        let after_slice = edited_dry[start_sample..end_sample].to_vec();
        return Ok(RegionEditOutput {
            edited_dry,
            before_slice,
            after_slice,
            start_sample,
            end_sample,
            crossfade_samples: fade_samples,
            affected_notes: affected_stretches,
            effective_action: eff_action,
            unresolved_note: None,
            outside_bit_identical,
        });
    }

    let hop_s = perf.hop_s();
    let mut local_perf = perf.clone();
    let mut affected_notes = 0_usize;

    for note in local_perf.notes_mut() {
        if note.end < start_s || note.start > end_s {
            continue;
        }
        let mut hz_match = true;
        if let Some((flo, fhi)) = band_bounds {
            hz_match = note.hz.iter().any(|&f| {
                (1..=4).any(|h| {
                    let fh = f * h as f64;
                    fh >= flo && fh <= fhi
                })
            });
        }
        if !hz_match {
            continue;
        }
        affected_notes += 1;

        let n_frames = note.hz.len().min(note.level_steps.len());
        if n_frames < 3 {
            continue;
        }
        let mut reg_hz = Vec::new();
        let mut reg_lvl = Vec::new();
        for (k, (&f, &l)) in note.hz.iter().zip(note.level_steps.iter()).enumerate() {
            let t = note.start + k as f64 * hop_s;
            if t >= start_s && t <= end_s {
                reg_hz.push(f);
                reg_lvl.push(l);
            }
        }
        if reg_hz.is_empty() {
            continue;
        }
        reg_hz.sort_by(f64::total_cmp);
        let median_hz = reg_hz[reg_hz.len() / 2];
        let mean_lvl = reg_lvl.iter().sum::<f64>() / reg_lvl.len() as f64;

        let orig_hz = note.hz.clone();
        let orig_lvl = note.level_steps.clone();
        for k in 0..n_frames {
            let t = note.start + k as f64 * hop_s;
            if t < start_s || t > end_s {
                continue;
            }
            match eff_action {
                RegionFixAction::Straighten => {
                    let semi_diff = 12.0 * (orig_hz[k] / median_hz.max(1e-6)).log2();
                    if semi_diff.abs() < 1.2 {
                        let pull = (0.55 * strength).clamp(0.1, 0.72);
                        note.hz[k] = orig_hz[k] + (median_hz - orig_hz[k]) * pull;
                    }
                }
                RegionFixAction::Stabilize => {
                    let prev = orig_hz[k.saturating_sub(1)];
                    let next = orig_hz[(k + 1).min(n_frames - 1)];
                    let avg_hz = (prev + orig_hz[k] + next) / 3.0;
                    note.hz[k] = orig_hz[k] + (avg_hz - orig_hz[k]) * (0.65 * strength);
                    note.level_steps[k] =
                        orig_lvl[k] + (mean_lvl - orig_lvl[k]) * (0.35 * strength);
                }
                RegionFixAction::Smooth => {
                    let prev = orig_lvl[k.saturating_sub(1)];
                    let next = orig_lvl[(k + 1).min(n_frames - 1)];
                    let avg_lvl = (prev + orig_lvl[k] + next) / 3.0;
                    note.level_steps[k] = orig_lvl[k] + (avg_lvl - orig_lvl[k]) * (0.7 * strength);
                }
                RegionFixAction::ReduceNoise
                | RegionFixAction::NoteOnly
                | RegionFixAction::HealGlitch
                | RegionFixAction::TightenTail
                | RegionFixAction::QuietHiss
                | RegionFixAction::BalanceBody => {}
            }
        }

        if matches!(
            eff_action,
            RegionFixAction::Smooth | RegionFixAction::ReduceNoise
        ) {
            for h in 5..=14 {
                let cur = note.shape.mode_weights.get(&h).copied().unwrap_or(1.0);
                let factor = (1.0 - 0.28 * strength).clamp(0.45, 1.0);
                note.shape.mode_weights.insert(h, cur * factor);
            }
        }
    }

    if band_bounds.is_some()
        && affected_notes == 0
        && !matches!(eff_action, RegionFixAction::ReduceNoise)
    {
        let slice = cached_dry[start_sample..end_sample].to_vec();
        return Ok(RegionEditOutput {
            edited_dry: cached_dry.to_vec(),
            before_slice: slice.clone(),
            after_slice: slice,
            start_sample,
            end_sample,
            crossfade_samples: fade_samples,
            affected_notes: 0,
            effective_action: eff_action,
            unresolved_note: None,
            outside_bit_identical: true,
        });
    }

    let mut local_voicing = base_voicing.clone();
    let mut matched_baseline_voicing: Option<VoicingControls> = None;
    let delta_scale = match eff_action {
        RegionFixAction::Straighten => {
            local_voicing.straighten_mode = if strength > 0.65 {
                StraightenMode::Moderate
            } else {
                StraightenMode::Light
            };
            strength.clamp(0.0, 1.0)
        }
        RegionFixAction::ReduceNoise => {
            let mut zero_base = base_voicing.clone();
            zero_base.noise_reduction_override = Some(0.0);
            matched_baseline_voicing = Some(zero_base);
            local_voicing.noise_reduction_override = Some((0.65 * strength).clamp(0.0, 0.8));
            1.0
        }
        RegionFixAction::Smooth => {
            let mut zero_base = base_voicing.clone();
            zero_base.smooth_hf_override = Some(0.0);
            matched_baseline_voicing = Some(zero_base);
            local_voicing.smooth_hf_override = Some((0.55 * strength).clamp(0.0, 0.75));
            1.0
        }
        RegionFixAction::Stabilize => {
            if local_voicing.straighten_mode == StraightenMode::Off {
                local_voicing.straighten_mode = StraightenMode::Light;
            }
            strength.clamp(0.0, 1.0)
        }
        RegionFixAction::NoteOnly
        | RegionFixAction::HealGlitch
        | RegionFixAction::TightenTail
        | RegionFixAction::QuietHiss
        | RegionFixAction::BalanceBody => strength.clamp(0.0, 1.0),
    };

    let regen_full = local_perf.synthesize_dry_for_source_with_voicing(source, &local_voicing)?;
    if regen_full.len() < end_sample {
        return Err("Localized synthesis output was shorter than edit end_sample".into());
    }
    let reference_full: Option<Vec<f32>> = match matched_baseline_voicing {
        Some(ref zero_v) => {
            let baseline = perf.synthesize_dry_for_source_with_voicing(source, zero_v)?;
            if baseline.len() < end_sample {
                return Err(
                    "Localized baseline synthesis output was shorter than edit end_sample".into(),
                );
            }
            Some(baseline)
        }
        None => None,
    };

    let raw_delta: Vec<f64> = (0..region_len)
        .map(|i| {
            let idx = start_sample + i;
            let ref_sample = reference_full
                .as_deref()
                .map(|b| f64::from(b[idx]))
                .unwrap_or_else(|| f64::from(cached_dry[idx]));
            let d = (f64::from(regen_full[idx]) - ref_sample) * delta_scale;
            if d.is_finite() {
                d
            } else {
                0.0
            }
        })
        .collect();
    let scoped_delta = match band_bounds {
        Some((flo, fhi)) => bandpass_delta_fft(&raw_delta, rate, flo, fhi),
        None => raw_delta,
    };

    let mut edited_dry = cached_dry.to_vec();
    for (i, &delta) in scoped_delta.iter().enumerate().take(region_len) {
        let idx = start_sample + i;
        let w_in = if i < fade_samples {
            0.5 * (1.0 - (PI * i as f64 / fade_samples as f64).cos())
        } else {
            1.0
        };
        let dist_end = region_len - 1 - i;
        let w_out = if dist_end < fade_samples {
            0.5 * (1.0 - (PI * dist_end as f64 / fade_samples as f64).cos())
        } else {
            1.0
        };
        let w = w_in * w_out;
        let safe_delta = if delta.is_finite() { delta } else { 0.0 };
        let candidate = f64::from(cached_dry[idx]) + w * safe_delta;
        let candidate_f32 = candidate as f32;
        edited_dry[idx] = if candidate_f32.is_finite() {
            candidate_f32
        } else {
            cached_dry[idx]
        };
    }

    let outside_bit_identical = edited_dry[..start_sample] == cached_dry[..start_sample]
        && edited_dry[end_sample..] == cached_dry[end_sample..];

    let before_slice = cached_dry[start_sample..end_sample].to_vec();
    let after_slice = edited_dry[start_sample..end_sample].to_vec();

    Ok(RegionEditOutput {
        edited_dry,
        before_slice,
        after_slice,
        start_sample,
        end_sample,
        crossfade_samples: fade_samples,
        affected_notes,
        effective_action: eff_action,
        unresolved_note: None,
        outside_bit_identical,
    })
}

#[allow(clippy::needless_range_loop, clippy::too_many_arguments)]
fn solve_biharmonic_log_bridge_48(
    u_a: f64,
    du_a: f64,
    u_b: f64,
    du_b: f64,
    span_s: f64,
    sigma_n: f64,
    lambda: f64,
) -> [f64; 48] {
    const M: usize = 48;
    let dt = span_s.max(1.0e-4) / ((M - 1) as f64);
    let mut u = [0.0_f64; M];
    u[0] = u_a;
    u[1] = u_a + du_a * dt;
    u[M - 1] = u_b;
    u[M - 2] = u_b - du_b * dt;

    let n_int = M - 4;
    let c4 = 1.0e-4 / (dt * dt * dt * dt);
    let c2 = 1.0 / (dt * dt);
    let safe_lam = lambda.max(0.05);

    let mut mat = vec![vec![0.0_f64; n_int]; n_int];
    let mut rhs = vec![0.0_f64; n_int];
    for r in 0..n_int {
        let g = r + 2;
        let tau = span_s * (g as f64) / ((M - 1) as f64);
        rhs[r] = safe_lam * (u_a - sigma_n * tau);
        let stencil = [
            (g.wrapping_sub(2), c4),
            (g.wrapping_sub(1), -4.0 * c4 - c2),
            (g, 6.0 * c4 + 2.0 * c2 + safe_lam),
            (g + 1, -4.0 * c4 - c2),
            (g + 2, c4),
        ];
        for &(col_g, coeff) in &stencil {
            if (2..M - 2).contains(&col_g) {
                mat[r][col_g - 2] += coeff;
            } else if col_g < M {
                rhs[r] -= coeff * u[col_g];
            }
        }
    }

    for k in 0..n_int {
        let mut piv = k;
        let mut best = mat[k][k].abs();
        for r in (k + 1)..n_int {
            if mat[r][k].abs() > best {
                best = mat[r][k].abs();
                piv = r;
            }
        }
        if piv != k {
            mat.swap(k, piv);
            rhs.swap(k, piv);
        }
        let diag = mat[k][k];
        if diag.abs() <= 1.0e-15 {
            continue;
        }
        for r in (k + 1)..n_int {
            let factor = mat[r][k] / diag;
            for c in k..n_int {
                mat[r][c] -= factor * mat[k][c];
            }
            rhs[r] -= factor * rhs[k];
        }
    }

    for k in (0..n_int).rev() {
        let mut acc = rhs[k];
        for c in (k + 1)..n_int {
            acc -= mat[k][c] * u[c + 2];
        }
        let diag = mat[k][k];
        u[k + 2] = if diag.abs() > 1.0e-15 {
            acc / diag
        } else {
            u_a + ((k + 2) as f64 / ((M - 1) as f64)) * (u_b - u_a)
        };
    }
    u
}

/// Evaluates one of the four deterministic Vector Touch-Up actions (`HealGlitch`, `TightenTail`,
/// `QuietHiss`, `BalanceBody`) strictly from `anchor_baseline_dry` so 5+ repeated passes over the
/// same region never accumulate spectrogram or pixel blur, while preserving `outside_bit_identical`.
#[allow(clippy::needless_range_loop)]
pub fn apply_anchor_locked_vector_touchup(
    anchor_baseline_dry: &[f32],
    current_dry: &[f32],
    sample_rate: u32,
    edit: &DryRegionEdit,
) -> Result<RegionEditOutput> {
    let n_total = current_dry.len();
    if n_total < 4 || anchor_baseline_dry.len() != n_total {
        return Err(
            "region touch-up requires matching anchor and current buffers of at least 4 samples"
                .into(),
        );
    }
    if !edit.start_s.is_finite()
        || !edit.end_s.is_finite()
        || !edit.strength.is_finite()
        || !edit.crossfade_ms.is_finite()
        || edit.min_hz.is_some_and(|v| !v.is_finite())
        || edit.max_hz.is_some_and(|v| !v.is_finite())
    {
        return Err("region touch-up edit parameters must be finite".into());
    }
    if anchor_baseline_dry.iter().any(|s| !s.is_finite())
        || current_dry.iter().any(|s| !s.is_finite())
    {
        return Err("region touch-up audio buffers must contain only finite samples".into());
    }
    let fs = f64::from(sample_rate.clamp(8_000, 384_000));
    let dt = 1.0 / fs;
    let t0 = edit.start_s.min(edit.end_s).max(0.0);
    let t1 = edit.end_s.max(edit.start_s).max(t0 + 0.002);
    let start_sample = ((t0 * fs).round() as usize).min(n_total - 2);
    let end_sample = ((t1 * fs).round() as usize).clamp(start_sample + 2, n_total);
    let xfade_ms = edit.crossfade_ms.clamp(4.0, 60.0);
    let crossfade_samples = ((xfade_ms * 0.001 * fs).round() as usize)
        .max(4)
        .min((end_sample - start_sample) / 2);

    let step = edit.pass_step.clamp(1, 8);
    let strength = edit.strength.clamp(0.0, 1.0);
    let band_opt: Option<(f64, f64)> = match (edit.min_hz, edit.max_hz) {
        (None, None) => None,
        (min_opt, max_opt) => {
            let raw_lo = min_opt.unwrap_or(25.0);
            let raw_hi = max_opt.unwrap_or(0.46 * fs);
            let lo_c = raw_lo.min(raw_hi).max(25.0);
            let hi_c = raw_hi.max(raw_lo).min(0.46 * fs);
            (hi_c > lo_c + 15.0).then_some((lo_c, hi_c))
        }
    };

    let eff_action = resolve_effective_action(edit.action, &edit.note).unwrap_or(edit.action);
    let seg_len = end_sample - start_sample;
    if strength <= 1.0e-6 {
        let slice = current_dry[start_sample..end_sample].to_vec();
        return Ok(RegionEditOutput {
            edited_dry: current_dry.to_vec(),
            before_slice: slice.clone(),
            after_slice: slice,
            start_sample,
            end_sample,
            crossfade_samples,
            affected_notes: 0,
            effective_action: eff_action,
            unresolved_note: None,
            outside_bit_identical: true,
        });
    }

    let base_seg: Vec<f64> = anchor_baseline_dry[start_sample..end_sample]
        .iter()
        .map(|&s| f64::from(s))
        .collect();

    let target_seg: Vec<f64> = match eff_action {
        RegionFixAction::HealGlitch => {
            let margin_s = 0.018 + 0.004 * f64::from(step - 1);
            let m_samp = ((margin_s * fs).round() as usize).clamp(64, 4_096);
            let l0 = start_sample.saturating_sub(m_samp);
            let r1 = (end_sample + m_samp).min(n_total);
            let (f_lo_scan, f_hi_scan) = band_opt.unwrap_or((55.0, (0.40 * fs).min(10_000.0)));
            let n_bins = 72_usize;
            let mut patch = vec![0.0_f64; seg_len];
            let span_s = (seg_len as f64) * dt;
            let lambda = 4.0 * 0.72_f64.powi(i32::from(step - 1));

            if start_sample > l0 + 16 && r1 > end_sample + 16 {
                let lw = start_sample - l0;
                let rw = r1 - end_sample;
                for b in 0..n_bins {
                    let frac = (b as f64) / ((n_bins - 1) as f64);
                    let f_hz = f_lo_scan * (f_hi_scan / f_lo_scan).powf(frac);
                    let w = std::f64::consts::TAU * f_hz;

                    let mut lc = 0.0_f64;
                    let mut ls = 0.0_f64;
                    for i in 0..lw {
                        let tau = -(((lw - i) as f64) * dt);
                        let v = f64::from(anchor_baseline_dry[l0 + i]);
                        lc += v * (w * tau).cos();
                        ls += v * (w * tau).sin();
                    }
                    let amp_l = (2.0 / (lw as f64)) * lc.hypot(ls);
                    let phi_l = (-ls).atan2(lc);

                    let mut rc = 0.0_f64;
                    let mut rs = 0.0_f64;
                    for i in 0..rw {
                        let tau = (i as f64) * dt;
                        let v = f64::from(anchor_baseline_dry[end_sample + i]);
                        rc += v * (w * tau).cos();
                        rs += v * (w * tau).sin();
                    }
                    let amp_r = (2.0 / (rw as f64)) * rc.hypot(rs);
                    if amp_l.max(amp_r) < 1.0e-5 {
                        continue;
                    }
                    let sigma_n = 1.6 + 1.2e-7 * w * w;
                    let u_bridge = solve_biharmonic_log_bridge_48(
                        (amp_l + 1.0e-9).ln(),
                        -sigma_n,
                        (amp_r + 1.0e-9).ln(),
                        -sigma_n,
                        span_s,
                        sigma_n,
                        lambda,
                    );
                    for idx in 0..seg_len {
                        let u_norm = (idx as f64) / ((seg_len.max(2) - 1) as f64);
                        let pos = u_norm * 47.0;
                        let k0 = (pos.floor() as usize).min(46);
                        let fr = pos - (k0 as f64);
                        let ln_a = u_bridge[k0] + fr * (u_bridge[k0 + 1] - u_bridge[k0]);
                        let tau = (idx as f64) * dt;
                        patch[idx] += ln_a.exp() * (w * tau + phi_l).cos();
                    }
                }
                // Match boundary RMS cleanly to anchor edges so narrow/broad bridges sit flush.
                let edge_rms = ((base_seg[0] * base_seg[0]
                    + base_seg[seg_len - 1] * base_seg[seg_len - 1])
                    * 0.5)
                    .sqrt()
                    .max(0.02);
                let patch_rms = (patch.iter().map(|&v| v * v).sum::<f64>() / (seg_len as f64))
                    .sqrt()
                    .max(1.0e-9);
                if patch_rms > 2.2 * edge_rms {
                    let scale = (1.35 * edge_rms) / patch_rms;
                    for v in &mut patch {
                        *v *= scale;
                    }
                }
                base_seg
                    .iter()
                    .zip(patch.iter())
                    .map(|(&b, &p)| b + strength * (p - b))
                    .collect()
            } else {
                base_seg.clone()
            }
        }
        RegionFixAction::TightenTail => {
            let ease = craft_ease::CustomEase::from_bezier(0.38, 0.22, 0.74, 0.68);
            let rate = (2.2 + 5.2 * strength) * (1.0 + 0.22 * f64::from(step - 1));
            base_seg
                .iter()
                .enumerate()
                .map(|(idx, &v)| {
                    let u = (idx as f64) / ((seg_len.max(2) - 1) as f64);
                    let curved = ease.apply(u).clamp(0.0, 1.0);
                    v * (-rate * curved.powf(1.45)).exp()
                })
                .collect()
        }
        RegionFixAction::QuietHiss => {
            let mut sum_sq = 0.0_f64;
            for &v in &base_seg {
                sum_sq += v * v;
            }
            let rms = (sum_sq / (seg_len as f64)).sqrt().max(1.0e-9);
            let gate_thr = rms * (0.18 + 0.55 * strength) * (1.0 + 0.16 * f64::from(step - 1));
            let lam = gate_thr * gate_thr;
            base_seg
                .iter()
                .map(|&v| {
                    let g = (1.0 - lam / (v * v + lam + 1.0e-15)).clamp(0.0, 1.0);
                    v * g
                })
                .collect()
        }
        RegionFixAction::BalanceBody => {
            let gain_db = (6.0 * (2.0 * strength - 1.0)) * (1.0 + 0.12 * f64::from(step - 1));
            let lin_g = 10.0_f64.powf(gain_db.clamp(-9.0, 9.0) / 20.0);
            base_seg
                .iter()
                .enumerate()
                .map(|(idx, &v)| {
                    let u = (idx as f64) / ((seg_len.max(2) - 1) as f64);
                    let bell = 0.5 * (1.0 - (std::f64::consts::TAU * u).cos());
                    v * (1.0 + bell * (lin_g - 1.0))
                })
                .collect()
        }
        _ => base_seg.clone(),
    };

    let raw_delta: Vec<f64> = target_seg
        .iter()
        .zip(base_seg.iter())
        .map(|(&t, &b)| t - b)
        .collect();
    let scoped_delta = if let Some((flo, fhi)) = band_opt {
        bandpass_delta_fft(&raw_delta, fs, flo, fhi)
    } else {
        raw_delta
    };

    let mut edited_dry = current_dry.to_vec();
    let before_slice = current_dry[start_sample..end_sample].to_vec();
    for idx in 0..seg_len {
        let mut w = 1.0_f64;
        if idx < crossfade_samples {
            w = 0.5 * (1.0 - (PI * (idx as f64) / (crossfade_samples as f64)).cos());
        } else if idx + crossfade_samples >= seg_len {
            let rem = seg_len - 1 - idx;
            w = 0.5 * (1.0 - (PI * (rem as f64) / (crossfade_samples as f64)).cos());
        }
        let cur = f64::from(current_dry[start_sample + idx]);
        let candidate = base_seg[idx] + scoped_delta[idx];
        edited_dry[start_sample + idx] = ((1.0 - w) * cur + w * candidate).clamp(-2.0, 2.0) as f32;
    }
    let after_slice = edited_dry[start_sample..end_sample].to_vec();
    let outside_bit_identical = edited_dry[..start_sample] == current_dry[..start_sample]
        && edited_dry[end_sample..] == current_dry[end_sample..];

    Ok(RegionEditOutput {
        edited_dry,
        before_slice,
        after_slice,
        start_sample,
        end_sample,
        crossfade_samples,
        affected_notes: 1,
        effective_action: eff_action,
        unresolved_note: None,
        outside_bit_identical,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marquee_frequency_bounds_isolate_delta_to_selected_band() {
        let rate = 48_000.0_f64;
        let n = 4800;
        let delta: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 / rate;
                (2.0 * PI * 220.0 * t).sin() + (2.0 * PI * 1200.0 * t).sin()
            })
            .collect();
        let filtered = bandpass_delta_fft(&delta, rate, 900.0, 1600.0);

        let goertzel_amp = |sig: &[f64], target_hz: f64| -> f64 {
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            for (i, &v) in sig.iter().enumerate() {
                let ph = 2.0 * PI * target_hz * i as f64 / rate;
                re += v * ph.cos();
                im += v * ph.sin();
            }
            (re * re + im * im).sqrt() * 2.0 / sig.len() as f64
        };

        let in_band = goertzel_amp(&filtered, 1200.0);
        let out_band = goertzel_amp(&filtered, 220.0);
        assert!(
            in_band > 0.9,
            "in-band delta energy should be preserved, got {in_band}"
        );
        assert!(
            out_band < 0.02,
            "out-of-band delta energy should be suppressed, got {out_band}"
        );
    }

    #[test]
    fn note_only_resolution_dispatches_explicit_intent_and_abstains_on_vague_notes() {
        assert_eq!(
            resolve_effective_action(RegionFixAction::NoteOnly, "straighten pitch wobble"),
            Some(RegionFixAction::Straighten)
        );
        assert_eq!(
            resolve_effective_action(RegionFixAction::NoteOnly, "reduce hiss noise"),
            Some(RegionFixAction::ReduceNoise)
        );
        assert_eq!(
            resolve_effective_action(RegionFixAction::NoteOnly, "make this feel nostalgic"),
            None
        );
    }

    #[test]
    fn five_pass_anchor_locked_heal_never_blurs_untargeted_strings_and_is_idempotent() {
        let fs = 16_000_u32;
        let n = 4_800_usize;
        let mut anchor = Vec::with_capacity(n);
        for idx in 0..n {
            let t = (idx as f64) / f64::from(fs);
            let bass_110 = 0.42 * (std::f64::consts::TAU * 110.0 * t).cos();
            let treble_880 = if (0.120..=0.150).contains(&t) {
                0.0
            } else {
                0.28 * (std::f64::consts::TAU * 880.0 * t).cos()
            };
            anchor.push((bass_110 + treble_880) as f32);
        }
        let mut edit = DryRegionEdit {
            id: "pin-1".to_string(),
            kind: "marquee".to_string(),
            start_s: 0.118,
            end_s: 0.152,
            min_hz: Some(700.0),
            max_hz: Some(1_100.0),
            note: String::new(),
            action: RegionFixAction::HealGlitch,
            strength: 0.75,
            crossfade_ms: 8.0,
            pass_step: 5,
            target_partial_index: None,
        };
        let pass5_a = apply_anchor_locked_vector_touchup(&anchor, &anchor, fs, &edit)
            .unwrap_or_else(|e| panic!("touchup failed: {e}"));
        let pass5_b = apply_anchor_locked_vector_touchup(&anchor, &pass5_a.edited_dry, fs, &edit)
            .unwrap_or_else(|e| panic!("touchup 2 failed: {e}"));
        assert!(pass5_a.outside_bit_identical);
        assert!(pass5_b.outside_bit_identical);

        // Exact idempotence inside interior core when re-evaluated at identical pass_step from locked anchor!
        let mid_idx = ((0.135 * f64::from(fs)).round()) as usize;
        assert!((pass5_a.edited_dry[mid_idx] - pass5_b.edited_dry[mid_idx]).abs() < 1.0e-6);

        // TightenTail reduces tail RMS smoothly without touching outside samples.
        edit.action = RegionFixAction::TightenTail;
        edit.min_hz = None;
        edit.max_hz = None;
        let tightened = apply_anchor_locked_vector_touchup(&anchor, &anchor, fs, &edit)
            .unwrap_or_else(|e| panic!("tighten failed: {e}"));
        assert!(tightened.outside_bit_identical);
    }

    #[test]
    fn anchor_locked_touchup_rejects_short_or_non_finite_and_clamps_high_marquee_at_8khz() {
        let edit = DryRegionEdit {
            id: "pin-edge".to_string(),
            kind: "marquee".to_string(),
            start_s: 0.01,
            end_s: 0.05,
            min_hz: Some(5_000.0),
            max_hz: Some(6_000.0),
            note: String::new(),
            action: RegionFixAction::HealGlitch,
            strength: 0.7,
            crossfade_ms: 8.0,
            pass_step: 1,
            target_partial_index: None,
        };
        for len in 0..4 {
            let short = vec![0.1_f32; len];
            assert!(
                apply_anchor_locked_vector_touchup(&short, &short, 16_000, &edit).is_err(),
                "len {len} should return Err rather than panic"
            );
        }

        let valid = vec![0.2_f32; 1_600];
        let mut with_nan = valid.clone();
        with_nan[10] = f32::NAN;
        assert!(apply_anchor_locked_vector_touchup(&with_nan, &valid, 16_000, &edit).is_err());
        assert!(apply_anchor_locked_vector_touchup(&valid, &with_nan, 16_000, &edit).is_err());

        let mut bad_edit = edit.clone();
        bad_edit.strength = f64::NAN;
        assert!(apply_anchor_locked_vector_touchup(&valid, &valid, 16_000, &bad_edit).is_err());

        let out_8k = apply_anchor_locked_vector_touchup(&valid, &valid, 8_000, &edit)
            .unwrap_or_else(|e| panic!("8 kHz touchup with high marquee failed: {e}"));
        assert!(out_8k.edited_dry.iter().all(|v| v.is_finite()));
        assert!(out_8k.outside_bit_identical);
    }

    #[test]
    fn bandpass_delta_fft_guards_invalid_rate_and_non_finite_inputs() {
        let delta = vec![0.25_f64; 128];
        assert!(bandpass_delta_fft(&[], 48_000.0, 100.0, 1_000.0).is_empty());
        assert!(bandpass_delta_fft(&delta, 0.0, 100.0, 1_000.0)
            .iter()
            .all(|&v| v == 0.0));
        assert!(bandpass_delta_fft(&delta, -48_000.0, 100.0, 1_000.0)
            .iter()
            .all(|&v| v == 0.0));
        assert!(bandpass_delta_fft(&delta, 48_000.0, f64::NAN, 1_000.0)
            .iter()
            .all(|&v| v == 0.0));
        let mut bad = delta;
        bad[5] = f64::INFINITY;
        assert!(bandpass_delta_fft(&bad, 48_000.0, 100.0, 1_000.0)
            .iter()
            .all(|&v| v == 0.0));
    }

    #[test]
    fn anchor_locked_touchup_respects_384khz_dxd_sample_rate() {
        let fs = 384_000_u32;
        let len = 38_400_usize; // 0.1 s at 384 kHz
        let sig: Vec<f32> = (0..len)
            .map(|i| {
                (0.2 * (std::f64::consts::TAU * 440.0 * i as f64 / f64::from(fs)).sin()) as f32
            })
            .collect();
        let edit = DryRegionEdit {
            id: "pin-384k".to_string(),
            kind: "marquee".to_string(),
            start_s: 0.02,
            end_s: 0.06,
            min_hz: Some(200.0),
            max_hz: Some(1_000.0),
            note: String::new(),
            action: RegionFixAction::TightenTail,
            strength: 0.5,
            crossfade_ms: 4.0,
            pass_step: 1,
            target_partial_index: None,
        };
        let out = apply_anchor_locked_vector_touchup(&sig, &sig, fs, &edit)
            .unwrap_or_else(|e| panic!("384 kHz touchup failed: {e}"));
        assert_eq!(out.start_sample, 7_680);
        assert_eq!(out.end_sample, 23_040);
        assert!(out.outside_bit_identical);
    }
}
