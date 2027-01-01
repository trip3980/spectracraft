//! Stage 1 DDSP voicing controls, character/path biquad conditioning, pitch stabilization, and spectral summary.

use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterTarget {
    #[default]
    Keep,
    Natural,
    Analog,
    Digital,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalPathStyle {
    #[default]
    Default,
    Miced,
    PickupDirect,
    AnalogPreamp,
    CleanDigital,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceCharacterVariant {
    #[default]
    Standard,
    Rich,
    Basic,
    Warm,
    Bright,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StraightenMode {
    #[default]
    Off,
    Light,
    Moderate,
}

/// Engineer-controlled Automatic Pitch Placement mode (`Priority 5`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchPlacementMode {
    #[default]
    Off,
    On,
}

impl PitchPlacementMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
        }
    }
}

/// Target-grid mode for optional `Note Consistency` (`Profile B`, separate from `A1` Pitch Placement).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteConsistencyTargetMode {
    #[default]
    Auto,
    ManualScale,
    Chromatic,
}

impl NoteConsistencyTargetMode {
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::ManualScale => "Scale",
            Self::Chromatic => "Chrom",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Auto => Self::ManualScale,
            Self::ManualScale => Self::Chromatic,
            Self::Chromatic => Self::Auto,
        }
    }
}

/// Non-destructive diagnostics returned by `Performance::evaluate_pitch_interpretation`.
#[derive(Clone, Debug, PartialEq)]
pub struct PitchInterpretationDiagnostics {
    pub total_shifts_cents: Vec<f64>,
    pub a1_shifts_cents: Vec<f64>,
    pub consistency_shifts_cents: Vec<f64>,
    pub skip_reasons: Vec<Option<String>>,
    pub inferred_tuning_cents: f64,
    pub suggested_scale_root_pc: Option<u8>,
    pub placed_note_count: usize,
    pub consistency_adjusted_count: usize,
    pub skipped_uncertain_count: usize,
    pub skipped_bend_count: usize,
    pub skipped_manual_override_count: usize,
    pub skipped_deadband_count: usize,
}

fn default_min_placement_confidence() -> f64 {
    0.55
}
fn default_max_placement_pull_cents() -> f64 {
    48.0
}
fn default_preserve_bend_slide_threshold_cents() -> f64 {
    85.0
}
fn default_note_consistency_strength() -> f64 {
    0.35
}
fn default_manual_scale_mask() -> u16 {
    0x0ab5
}
fn default_reference_a4_hz() -> f64 {
    440.0
}
fn default_note_consistency_max_cents() -> f64 {
    35.0
}
fn default_note_consistency_deadband_cents() -> f64 {
    3.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PitchInterpretationConfig {
    #[serde(default = "default_min_placement_confidence")]
    pub min_placement_confidence: f64,
    #[serde(default = "default_max_placement_pull_cents")]
    pub max_placement_pull_cents: f64,
    #[serde(default = "default_preserve_bend_slide_threshold_cents")]
    pub preserve_bend_slide_threshold_cents: f64,
    #[serde(default)]
    pub note_consistency_enabled: bool,
    #[serde(default = "default_note_consistency_strength")]
    pub note_consistency_strength: f64,
    #[serde(default)]
    pub note_consistency_strength_configured: bool,
    #[serde(default)]
    pub note_consistency_mode: NoteConsistencyTargetMode,
    #[serde(default)]
    pub manual_scale_root_pc: u8,
    #[serde(default = "default_manual_scale_mask")]
    pub manual_scale_mask: u16,
    #[serde(default = "default_reference_a4_hz")]
    pub reference_a4_hz: f64,
    #[serde(default = "default_note_consistency_max_cents")]
    pub note_consistency_max_cents: f64,
    #[serde(default = "default_note_consistency_deadband_cents")]
    pub note_consistency_deadband_cents: f64,
}

impl Default for PitchInterpretationConfig {
    fn default() -> Self {
        Self {
            min_placement_confidence: default_min_placement_confidence(),
            max_placement_pull_cents: default_max_placement_pull_cents(),
            preserve_bend_slide_threshold_cents: default_preserve_bend_slide_threshold_cents(),
            note_consistency_enabled: false,
            note_consistency_strength: default_note_consistency_strength(),
            note_consistency_strength_configured: false,
            note_consistency_mode: NoteConsistencyTargetMode::Auto,
            manual_scale_root_pc: 0,
            manual_scale_mask: default_manual_scale_mask(),
            reference_a4_hz: default_reference_a4_hz(),
            note_consistency_max_cents: default_note_consistency_max_cents(),
            note_consistency_deadband_cents: default_note_consistency_deadband_cents(),
        }
    }
}

impl PitchInterpretationConfig {
    pub const INITIAL_SPEC_CONSISTENCY_STRENGTH: f64 = 0.50;

    pub fn validated(self) -> Self {
        let mask = self.manual_scale_mask & 0x0fff;
        Self {
            min_placement_confidence: if self.min_placement_confidence.is_finite() {
                self.min_placement_confidence.clamp(0.25, 0.95)
            } else {
                default_min_placement_confidence()
            },
            max_placement_pull_cents: if self.max_placement_pull_cents.is_finite() {
                self.max_placement_pull_cents.clamp(5.0, 100.0)
            } else {
                default_max_placement_pull_cents()
            },
            preserve_bend_slide_threshold_cents: if self
                .preserve_bend_slide_threshold_cents
                .is_finite()
            {
                self.preserve_bend_slide_threshold_cents.clamp(35.0, 250.0)
            } else {
                default_preserve_bend_slide_threshold_cents()
            },
            note_consistency_enabled: self.note_consistency_enabled,
            note_consistency_strength: if self.note_consistency_strength.is_finite() {
                self.note_consistency_strength.clamp(0.0, 1.0)
            } else {
                default_note_consistency_strength()
            },
            note_consistency_strength_configured: self.note_consistency_strength_configured,
            note_consistency_mode: self.note_consistency_mode,
            manual_scale_root_pc: self.manual_scale_root_pc % 12,
            manual_scale_mask: if mask == 0 {
                default_manual_scale_mask()
            } else {
                mask
            },
            reference_a4_hz: if self.reference_a4_hz.is_finite() {
                self.reference_a4_hz.clamp(415.0, 466.0)
            } else {
                default_reference_a4_hz()
            },
            note_consistency_max_cents: if self.note_consistency_max_cents.is_finite() {
                self.note_consistency_max_cents.clamp(5.0, 60.0)
            } else {
                default_note_consistency_max_cents()
            },
            note_consistency_deadband_cents: if self.note_consistency_deadband_cents.is_finite() {
                self.note_consistency_deadband_cents.clamp(0.0, 15.0)
            } else {
                default_note_consistency_deadband_cents()
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoicingControls {
    #[serde(default)]
    pub character_target: CharacterTarget,
    #[serde(default)]
    pub signal_path: SignalPathStyle,
    #[serde(default)]
    pub source_variant: SourceCharacterVariant,
    #[serde(default)]
    pub straighten_mode: StraightenMode,
    #[serde(default = "default_true")]
    pub straighten_preserve_bends: bool,
    #[serde(default = "default_profile_guidance")]
    pub profile_guidance_strength: f64,
    #[serde(default)]
    pub noise_reduction_override: Option<f64>,
    #[serde(default)]
    pub smooth_hf_override: Option<f64>,
    #[serde(default)]
    pub pitch_placement_mode: PitchPlacementMode,
    #[serde(default)]
    pub pitch_interpretation: PitchInterpretationConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_seed_override: Option<u64>,
}

fn default_true() -> bool {
    true
}
fn default_profile_guidance() -> f64 {
    0.75
}

impl Default for VoicingControls {
    fn default() -> Self {
        Self {
            character_target: CharacterTarget::Keep,
            signal_path: SignalPathStyle::Default,
            source_variant: SourceCharacterVariant::Standard,
            straighten_mode: StraightenMode::Off,
            straighten_preserve_bends: true,
            profile_guidance_strength: 0.75,
            noise_reduction_override: None,
            smooth_hf_override: None,
            pitch_placement_mode: PitchPlacementMode::Off,
            pitch_interpretation: PitchInterpretationConfig::default(),
            render_seed_override: None,
        }
    }
}

impl VoicingControls {
    pub fn is_neutral_default(&self) -> bool {
        self.character_target == CharacterTarget::Keep
            && self.signal_path == SignalPathStyle::Default
            && self.source_variant == SourceCharacterVariant::Standard
            && self.straighten_mode == StraightenMode::Off
            && self.noise_reduction_override.is_none()
            && self.smooth_hf_override.is_none()
            && self.pitch_placement_mode == PitchPlacementMode::Off
            && !self.pitch_interpretation.note_consistency_enabled
            && self.render_seed_override.is_none()
    }
}

/// Mild, bend-preserving pitch stabilization for wobbly contours.
pub fn stabilize_note_pitch_mild(
    hz: &[f64],
    mode: StraightenMode,
    preserve_bends: bool,
) -> Vec<f64> {
    let n = hz.len();
    if n < 4 || mode == StraightenMode::Off {
        return hz.to_vec();
    }
    let mut sorted: Vec<f64> = hz
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    let m = sorted.len();
    if m < 4 {
        return hz.to_vec();
    }
    sorted.sort_by(f64::total_cmp);
    let p15 = sorted[m / 7];
    let p85 = sorted[(m * 6) / 7];
    let macro_span_st = (12.0 * (p85.log2() - p15.max(1e-6).log2())).abs();
    let median_hz = sorted[m / 2];

    let bend_note = preserve_bends && macro_span_st > 1.1;
    let pull = match mode {
        StraightenMode::Off => 0.0,
        StraightenMode::Light => 0.35,
        StraightenMode::Moderate => 0.65,
    };

    let mut out = hz.to_vec();
    for i in 1..(n - 1) {
        let cur = hz[i];
        if !cur.is_finite() || cur <= 0.0 {
            continue;
        }
        let prev_ok = hz[i - 1].is_finite() && hz[i - 1] > 0.0;
        let next_ok = hz[i + 1].is_finite() && hz[i + 1] > 0.0;
        let mut sum = cur;
        let mut count = 1.0_f64;
        if prev_ok {
            sum += hz[i - 1];
            count += 1.0;
        }
        if next_ok {
            sum += hz[i + 1];
            count += 1.0;
        }
        let local_avg = sum / count;
        if !local_avg.is_finite() {
            continue;
        }
        if bend_note {
            if prev_ok && next_ok {
                let d1 = cur - hz[i - 1];
                let d2 = hz[i + 1] - cur;
                if d1.is_finite() && d2.is_finite() && d1 * d2 < 0.0 {
                    let cand = cur + (local_avg - cur) * (pull * 0.75);
                    if cand.is_finite() {
                        out[i] = cand;
                    }
                }
            }
        } else {
            let blended_target = 0.55 * local_avg + 0.45 * median_hz;
            let cand = cur + (blended_target - cur) * pull;
            if cand.is_finite() {
                out[i] = cand;
            }
        }
    }
    out
}

pub fn apply_biquad_peaking(buf: &mut [f64], rate: f64, f0: f64, q: f64, gain_db: f64) {
    if !rate.is_finite()
        || rate <= 0.0
        || !f0.is_finite()
        || !q.is_finite()
        || !gain_db.is_finite()
        || f0 <= 10.0
        || f0 >= rate * 0.46
        || gain_db.abs() < 1e-4
    {
        return;
    }
    let safe_gain_db = gain_db.clamp(-48.0, 48.0);
    let a = 10_f64.powf(safe_gain_db / 40.0);
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() / (2.0 * q.clamp(0.25, 40.0));
    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha / a;
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for s in buf.iter_mut() {
        let x0 = if s.is_finite() { *s } else { 0.0 };
        let raw_y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        let y0 = if !raw_y0.is_finite() || raw_y0.abs() < 1.0e-15 {
            0.0
        } else {
            raw_y0
        };
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        *s = y0;
    }
}

pub fn apply_biquad_lowpass(buf: &mut [f64], rate: f64, f0: f64, q: f64) {
    if !rate.is_finite()
        || rate <= 0.0
        || !f0.is_finite()
        || !q.is_finite()
        || f0 <= 20.0
        || f0 >= rate * 0.46
    {
        return;
    }
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() / (2.0 * q.clamp(0.4, 40.0));
    let b0 = (1.0 - cos_w) * 0.5;
    let b1 = 1.0 - cos_w;
    let b2 = (1.0 - cos_w) * 0.5;
    let a0 = 1.0 + alpha;
    let a1 = -2.0 * cos_w;
    let a2 = 1.0 - alpha;
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for s in buf.iter_mut() {
        let x0 = if s.is_finite() { *s } else { 0.0 };
        let raw_y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        let y0 = if !raw_y0.is_finite() || raw_y0.abs() < 1.0e-15 {
            0.0
        } else {
            raw_y0
        };
        x2 = x1;
        x1 = x0;
        y2 = y1;
        y1 = y0;
        *s = y0;
    }
}

pub fn apply_character_and_path_conditioning(
    buf: &mut [f64],
    rate: f64,
    voicing: &VoicingControls,
) {
    if !voicing.profile_guidance_strength.is_finite() {
        return;
    }
    let guide = voicing.profile_guidance_strength.clamp(0.0, 1.0);
    if guide <= 0.02 {
        return;
    }
    match voicing.character_target {
        CharacterTarget::Keep => {}
        CharacterTarget::Natural => {
            apply_biquad_peaking(buf, rate, 220.0, 0.9, 1.1 * guide);
            apply_biquad_peaking(buf, rate, 5200.0, 0.8, 1.2 * guide);
        }
        CharacterTarget::Analog => {
            apply_biquad_peaking(buf, rate, 150.0, 0.9, 2.4 * guide);
            apply_biquad_peaking(buf, rate, 3200.0, 1.0, -1.2 * guide);
            apply_biquad_lowpass(buf, rate, 11_500.0, 0.707);
            let drive = 1.0 + 0.9 * guide;
            let inv_tanh = 1.0 / drive.tanh();
            for s in buf.iter_mut() {
                let x = if s.is_finite() {
                    s.clamp(-1.0e6, 1.0e6)
                } else {
                    0.0
                };
                let sat = (drive * (x + 0.06 * x * x)).tanh() * inv_tanh;
                let mixed = x * (1.0 - 0.55 * guide) + sat * (0.55 * guide);
                *s = if !mixed.is_finite() || mixed.abs() < 1.0e-15 {
                    0.0
                } else {
                    mixed
                };
            }
        }
        CharacterTarget::Digital => {
            apply_biquad_peaking(buf, rate, 260.0, 1.0, -0.8 * guide);
            apply_biquad_peaking(buf, rate, 6500.0, 0.9, 1.5 * guide);
        }
    }
    match voicing.signal_path {
        SignalPathStyle::Default => {}
        SignalPathStyle::Miced => {
            apply_biquad_peaking(buf, rate, 190.0, 1.0, 1.6 * guide);
            apply_biquad_peaking(buf, rate, 4200.0, 1.1, 1.4 * guide);
        }
        SignalPathStyle::PickupDirect => {
            apply_biquad_peaking(buf, rate, 1100.0, 1.2, 2.2 * guide);
            apply_biquad_lowpass(buf, rate, 5800.0, 0.75);
        }
        SignalPathStyle::AnalogPreamp => {
            apply_biquad_peaking(buf, rate, 130.0, 0.9, 2.6 * guide);
            let drive = 1.0 + 0.75 * guide;
            let inv_tanh = 1.0 / drive.tanh();
            for s in buf.iter_mut() {
                let x = if s.is_finite() { *s } else { 0.0 };
                let out = (x * drive).tanh() * inv_tanh;
                *s = if !out.is_finite() || out.abs() < 1.0e-15 {
                    0.0
                } else {
                    out
                };
            }
        }
        SignalPathStyle::CleanDigital => {
            apply_biquad_peaking(buf, rate, 400.0, 0.9, -0.6 * guide);
            apply_biquad_peaking(buf, rate, 8000.0, 0.8, 1.0 * guide);
        }
    }
    match voicing.source_variant {
        SourceCharacterVariant::Standard => {}
        SourceCharacterVariant::Rich => {
            apply_biquad_peaking(buf, rate, 210.0, 0.9, 2.2 * guide);
            apply_biquad_peaking(buf, rate, 2600.0, 1.1, 1.6 * guide);
        }
        SourceCharacterVariant::Basic => {
            apply_biquad_peaking(buf, rate, 180.0, 1.0, -1.2 * guide);
            apply_biquad_lowpass(buf, rate, 7000.0, 0.707);
        }
        SourceCharacterVariant::Warm => {
            apply_biquad_peaking(buf, rate, 180.0, 0.9, 2.8 * guide);
            apply_biquad_lowpass(buf, rate, 6200.0, 0.707);
        }
        SourceCharacterVariant::Bright => {
            apply_biquad_peaking(buf, rate, 3500.0, 1.0, 3.0 * guide);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SpectralSummary {
    pub peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub spectral_centroid_hz: f64,
    pub low_band_pct: f64,
    pub mid_band_pct: f64,
    pub high_band_pct: f64,
}

/// Measure overall spectral centroid and 3-band energy balance (`<350 Hz`, `350–2000 Hz`, `>2000 Hz`).
pub fn measure_spectral_summary(samples: &[f32], rate: u32) -> SpectralSummary {
    let mut peak = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    for &s in samples {
        let v = if s.is_finite() { f64::from(s) } else { 0.0 };
        peak = peak.max(v.abs());
        sq_sum += v * v;
    }
    let rms = (sq_sum / samples.len().max(1) as f64).sqrt();
    let n = 4096_usize;
    let hop = 2048_usize;
    let fft = FftPlanner::<f64>::new().plan_fft_forward(n);
    let win: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())
        .collect();
    let mut buf = vec![Complex::new(0.0, 0.0); n];
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let mut low = 0.0_f64;
    let mut mid = 0.0_f64;
    let mut high = 0.0_f64;
    let bin_hz = f64::from(rate.clamp(8_000, 384_000)) / n as f64;
    let mut pos = 0;
    while pos + n <= samples.len() || pos == 0 {
        for i in 0..n {
            let raw = samples.get(pos + i).copied().unwrap_or(0.0);
            let x = if raw.is_finite() { f64::from(raw) } else { 0.0 };
            buf[i] = Complex::new(x * win[i], 0.0);
        }
        fft.process(&mut buf);
        for (k, c) in buf.iter().enumerate().take(n / 2).skip(1) {
            let hz = k as f64 * bin_hz;
            let p = c.norm_sqr();
            num += hz * p;
            den += p;
            if hz < 350.0 {
                low += p;
            } else if hz < 2000.0 {
                mid += p;
            } else {
                high += p;
            }
        }
        if pos + n >= samples.len() {
            break;
        }
        pos += hop;
    }
    let total = (low + mid + high).max(1e-30);
    SpectralSummary {
        peak_dbfs: (peak > 1e-12).then(|| 20.0 * peak.log10()),
        rms_dbfs: (rms > 1e-12).then(|| 20.0 * rms.log10()),
        spectral_centroid_hz: if den > 1e-30 { num / den } else { 0.0 },
        low_band_pct: 100.0 * low / total,
        mid_band_pct: 100.0 * mid / total,
        high_band_pct: 100.0 * high / total,
    }
}

/// Deterministic zero-centered white noise sample in `[-1.0, +1.0]` using upper 32 LCG bits.
#[inline]
pub fn next_centered_white_noise(noise_state: &mut u64) -> f64 {
    *noise_state = noise_state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let u = (*noise_state >> 32) as u32;
    (f64::from(u) / f64::from(u32::MAX)) * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voicing_defaults_are_neutral_and_stabilizer_preserves_macro_bends() {
        let v = VoicingControls::default();
        assert!(v.is_neutral_default());
        let bend: Vec<f64> = (0..40).map(|i| 220.0 + 40.0 * (i as f64 / 39.0)).collect();
        let out = stabilize_note_pitch_mild(&bend, StraightenMode::Moderate, true);
        assert_eq!(out, bend);
    }

    #[test]
    fn biquad_and_character_conditioning_ignore_non_finite_parameters() {
        let orig = [0.1_f64, -0.2, 0.3, -0.4];
        let mut buf = orig;
        apply_biquad_peaking(&mut buf, f64::NAN, 1000.0, 1.0, 3.0);
        apply_biquad_peaking(&mut buf, 48_000.0, f64::NAN, 1.0, 3.0);
        apply_biquad_peaking(&mut buf, 48_000.0, 1000.0, f64::NAN, 3.0);
        apply_biquad_peaking(&mut buf, 48_000.0, 1000.0, 1.0, f64::NAN);
        apply_biquad_lowpass(&mut buf, 48_000.0, f64::NAN, 0.707);
        apply_biquad_lowpass(&mut buf, 48_000.0, 2000.0, f64::INFINITY);
        let voicing = VoicingControls {
            character_target: CharacterTarget::Analog,
            profile_guidance_strength: f64::NAN,
            ..VoicingControls::default()
        };
        apply_character_and_path_conditioning(&mut buf, 48_000.0, &voicing);
        assert_eq!(buf, orig);
    }

    #[test]
    fn adversarial_voicing_biquad_conditioning_and_spectral_summary_guard_extremes() {
        // C2: finite gain_db = 20_000.0 overflows 10^(gain_db/40) to +Inf -> NaN buffer poisoning
        let mut buf_gain = [0.25_f64, -0.25, 0.25, -0.25];
        apply_biquad_peaking(&mut buf_gain, 48_000.0, 1000.0, 1.0, 20_000.0);
        assert!(buf_gain.iter().all(|v| v.is_finite()));
        let mut buf_cut = [0.25_f64, -0.25, 0.25, -0.25];
        apply_biquad_peaking(&mut buf_cut, 48_000.0, 1000.0, 1.0, -20_000.0);
        assert!(buf_cut.iter().all(|v| v.is_finite()));

        // C2: single NaN sample must not latch IIR feedback into permanent NaN across tail
        let mut buf_nan = [0.2_f64, f64::NAN, 0.1, 0.1, 0.1];
        apply_biquad_lowpass(&mut buf_nan, 48_000.0, 4000.0, 0.707);
        assert!(buf_nan.iter().all(|v| v.is_finite()));

        // C3: Analog saturation with NaN sample stays finite
        let mut buf_sat = [0.1_f64, f64::NAN, 0.2];
        let voicing = VoicingControls {
            character_target: CharacterTarget::Analog,
            signal_path: SignalPathStyle::AnalogPreamp,
            profile_guidance_strength: 0.8,
            ..VoicingControls::default()
        };
        apply_character_and_path_conditioning(&mut buf_sat, 48_000.0, &voicing);
        assert!(buf_sat.iter().all(|v| v.is_finite()));

        // C4: measure_spectral_summary clamps rate <= 384_000 so centroid stays physical
        let sig: Vec<f32> = (0..4096)
            .map(|i| 0.3 * (TAU * 440.0 * (i as f64) / 48_000.0).sin() as f32)
            .collect();
        let sum = measure_spectral_summary(&sig, u32::MAX);
        assert!(sum.spectral_centroid_hz <= 192_000.0);

        // C5: stabilize_note_pitch_mild with 1.0e308 samples must not overflow sum to Inf/NaN
        let huge_hz = [1.0e-5_f64, 1.0e308, 1.0e308, 1.0e308, 1.0e308];
        let out_hz = stabilize_note_pitch_mild(&huge_hz, StraightenMode::Moderate, true);
        assert!(out_hz.iter().all(|v| v.is_finite()));

        // Stage 4: subnormal inputs flush cleanly to 0.0 across Analog + AnalogPreamp conditioning
        let mut sub_buf = [1.0e-20_f64, -1.0e-22, 1.0e-300, 0.0];
        apply_character_and_path_conditioning(&mut sub_buf, 8_000.0, &voicing);
        assert!(sub_buf.iter().all(|&v| v == 0.0));
        let empty_sum = measure_spectral_summary(&[], 8_000);
        assert_eq!(empty_sum.spectral_centroid_hz, 0.0);
    }
}
