// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Stateless second-order biquad DSP chains, capsule profile approximations,
//! headroom enforcement, and post-dry-review guitar capture variants for `capture`.

use super::{render, DryReviewStatus, ExportVariant, Material, Mic, Room, Setup};
use crate::Result;

/// Standard second-order biquad filter (Direct Form II Transposed).
#[derive(Clone, Copy)]
pub(super) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn from_norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || a0.abs() < 1e-12 {
            return Self::unity();
        }
        let (nb0, nb1, nb2, na1, na2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
        if !nb0.is_finite()
            || !nb1.is_finite()
            || !nb2.is_finite()
            || !na1.is_finite()
            || !na2.is_finite()
        {
            return Self::unity();
        }
        Self {
            b0: nb0,
            b1: nb1,
            b2: nb2,
            a1: na1,
            a2: na2,
            z1: 0.,
            z2: 0.,
        }
    }

    pub(super) fn highpass(rate: f64, hz: f64, q: f64) -> Self {
        let rate = if rate.is_finite() {
            rate.max(100.0)
        } else {
            48_000.0
        };
        let hz = if hz.is_finite() { hz } else { 20.0 };
        let q = if q.is_finite() { q.max(0.1) } else { 0.707 };
        let w = std::f64::consts::TAU * hz.clamp(10., rate * 0.45) / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2. * q);
        Self::from_norm(
            (1. + c) * 0.5,
            -(1. + c),
            (1. + c) * 0.5,
            1. + alpha,
            -2. * c,
            1. - alpha,
        )
    }

    fn lowpass(rate: f64, hz: f64, q: f64) -> Self {
        let rate = if rate.is_finite() {
            rate.max(100.0)
        } else {
            48_000.0
        };
        let hz = if hz.is_finite() { hz } else { 10_000.0 };
        let q = if q.is_finite() { q.max(0.1) } else { 0.707 };
        let w = std::f64::consts::TAU * hz.clamp(20., rate * 0.46) / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2. * q);
        Self::from_norm(
            (1. - c) * 0.5,
            1. - c,
            (1. - c) * 0.5,
            1. + alpha,
            -2. * c,
            1. - alpha,
        )
    }

    fn peaking(rate: f64, hz: f64, q: f64, gain_db: f64) -> Self {
        let rate = if rate.is_finite() {
            rate.max(100.0)
        } else {
            48_000.0
        };
        let hz = if hz.is_finite() { hz } else { 1000.0 };
        let q = if q.is_finite() { q.max(0.1) } else { 0.707 };
        let gain_db = if gain_db.is_finite() {
            gain_db.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        let w = std::f64::consts::TAU * hz.clamp(20., rate * 0.45) / rate;
        let (s, c) = w.sin_cos();
        let a = 10_f64.powf(gain_db / 40.);
        let alpha = s / (2. * q);
        Self::from_norm(
            1. + alpha * a,
            -2. * c,
            1. - alpha * a,
            1. + alpha / a,
            -2. * c,
            1. - alpha / a,
        )
    }

    fn high_shelf(rate: f64, hz: f64, q: f64, gain_db: f64) -> Self {
        let rate = if rate.is_finite() {
            rate.max(100.0)
        } else {
            48_000.0
        };
        let hz = if hz.is_finite() { hz } else { 8000.0 };
        let q = if q.is_finite() { q.max(0.1) } else { 0.707 };
        let gain_db = if gain_db.is_finite() {
            gain_db.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        let w = std::f64::consts::TAU * hz.clamp(20., rate * 0.45) / rate;
        let (s, c) = w.sin_cos();
        let a = 10_f64.powf(gain_db / 40.);
        let beta = (a.sqrt() / q) * s;
        Self::from_norm(
            a * ((a + 1.) + (a - 1.) * c + beta),
            -2. * a * ((a - 1.) + (a + 1.) * c),
            a * ((a + 1.) + (a - 1.) * c - beta),
            (a + 1.) - (a - 1.) * c + beta,
            2. * ((a - 1.) - (a + 1.) * c),
            (a + 1.) - (a - 1.) * c - beta,
        )
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let x = if x.is_finite() { x } else { 0.0 };
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = if !z1.is_finite() || z1.abs() < 1.0e-15 {
            0.0
        } else {
            z1
        };
        self.z2 = if !z2.is_finite() || z2.abs() < 1.0e-15 {
            0.0
        } else {
            z2
        };
        if !y.is_finite() || y.abs() < 1.0e-15 {
            0.0
        } else {
            y
        }
    }
}

#[inline]
fn clean_f32(v: f32) -> f32 {
    if v.is_finite() && f64::from(v).abs() >= 1.0e-15 {
        v
    } else {
        0.0
    }
}

pub(super) fn apply_biquad_chain(input: &[f32], filters: &mut [Biquad]) -> Vec<f32> {
    input
        .iter()
        .map(|&s| {
            let mut v = f64::from(s);
            for f in filters.iter_mut() {
                v = f.process(v);
            }
            clean_f32(v as f32)
        })
        .collect()
}

/// Keep unmastered editing headroom (no brickwall limiting; constant scale only if peak > ceiling).
pub fn enforce_editing_headroom(samples: &[f32], peak_ceiling: f32) -> (Vec<f32>, f32) {
    if !peak_ceiling.is_finite() || peak_ceiling <= 0.0 {
        return (samples.iter().copied().map(clean_f32).collect(), 1.0);
    }
    let peak = samples
        .iter()
        .filter(|v| v.is_finite())
        .map(|v| v.abs())
        .fold(0_f32, f32::max);
    let gain = if peak > peak_ceiling && peak > 0. {
        peak_ceiling / peak
    } else {
        1.0
    };
    (samples.iter().map(|&v| clean_f32(v * gain)).collect(), gain)
}

pub(super) fn apply_mic_profile(
    input: &[f32],
    rate: u32,
    profile: crate::studio_catalog::MicRendererProfile,
) -> Vec<f32> {
    use crate::studio_catalog::MicRendererProfile;
    let fs = f64::from(rate);
    let mut filters = match profile {
        MicRendererProfile::FlatIdeal => return input.iter().copied().map(clean_f32).collect(),
        MicRendererProfile::DynamicSm7Class => vec![
            Biquad::highpass(fs, 55., 0.707),
            Biquad::peaking(fs, 200., 0.9, 1.2),
            Biquad::peaking(fs, 3400., 1.1, 1.9),
            Biquad::lowpass(fs, (10_500_f64).min(fs * 0.45), 0.707),
        ],
        MicRendererProfile::DynamicPresence57Class => vec![
            Biquad::highpass(fs, 70., 0.707),
            Biquad::peaking(fs, 4800., 1.2, 2.8),
            Biquad::lowpass(fs, (11_000_f64).min(fs * 0.45), 0.707),
        ],
        MicRendererProfile::SmallCondenserNeutral => vec![
            Biquad::highpass(fs, 30., 0.707),
            Biquad::high_shelf(fs, (8000_f64).min(fs * 0.44), 0.75, 0.7),
        ],
        MicRendererProfile::LargeCondenserWarm => vec![
            Biquad::highpass(fs, 35., 0.707),
            Biquad::peaking(fs, 160., 0.85, 1.1),
            Biquad::peaking(fs, 5500., 1.0, 1.5),
        ],
        MicRendererProfile::RibbonSmooth => vec![
            Biquad::highpass(fs, 40., 0.707),
            Biquad::peaking(fs, 180., 0.85, 1.6),
            Biquad::lowpass(fs, (7500_f64).min(fs * 0.45), 0.65),
        ],
        MicRendererProfile::BoundaryOmniFlat => vec![Biquad::highpass(fs, 20., 0.707)],
    };
    apply_biquad_chain(input, &mut filters)
}

/// Natural amp-to-mic capture setup: labeled approximation of an SM7-class dynamic
/// cardioid microphone at ~2 ft (0.6096 m) in a foam-treated 10 x 10 x 10 ft room.
pub fn natural_sm7_room_setup() -> Setup {
    Setup {
        room: Room::Studio,
        mic: Mic::Cardioid,
        // 10 ft x 10 ft x 10 ft foam-treated room in metres.
        custom_dimensions: Some([3.048, 3.048, 3.048]),
        // Heavy acoustic foam on walls and ceiling, treated floor pad.
        custom_materials: Some([
            Material::HeavyTreatment,
            Material::Treatment,
            Material::HeavyTreatment,
        ]),
        // 2 ft = 0.6096 m forward from forward-facing source.
        offset: [0.0, 0.6096, 0.0],
    }
}

/// Natural: clean combo amp voicing -> padded 10x10x10 ft room at ~2 ft -> SM7-class
/// dynamic microphone approximation (labeled model, not a measured unit IR).
pub fn render_natural_amp_mic(dry: &[f32], rate: u32) -> Vec<f32> {
    let safe_rate = rate.clamp(8_000, 384_000);
    let fs = f64::from(safe_rate);
    // Clean 1x12 open-back guitar combo speaker voicing (linear, clean headroom).
    let mut amp_voicing = vec![
        Biquad::highpass(fs, 75., 0.72),
        Biquad::peaking(fs, 145., 1.1, 1.8),
        Biquad::peaking(fs, 480., 1.0, -1.5),
        Biquad::peaking(fs, 2200., 1.2, 2.4),
        Biquad::lowpass(fs, 5400., 0.78),
    ];
    let amped = apply_biquad_chain(dry, &mut amp_voicing);
    let in_room = render(&amped, safe_rate, natural_sm7_room_setup());
    // Labeled approximation of SM7-class dynamic capsule response (smooth sub-55 Hz rolloff,
    // mild 200 Hz body, gentle 3.4 kHz presence rise, smooth >10 kHz air rolloff).
    let mut sm7_approx = vec![
        Biquad::highpass(fs, 55., 0.707),
        Biquad::peaking(fs, 200., 0.9, 1.2),
        Biquad::peaking(fs, 3400., 1.1, 1.9),
        Biquad::lowpass(fs, (10_500_f64).min(fs * 0.45), 0.707),
    ];
    let mic = apply_biquad_chain(&in_room, &mut sm7_approx);
    enforce_editing_headroom(&mic, 0.707).0
}

/// Digital: clean direct/modeled capture path (linear high-Z buffer, crisp articulation,
/// zero room reflections, unmastered editing headroom).
pub fn render_digital_direct(dry: &[f32], rate: u32) -> Vec<f32> {
    let fs = f64::from(rate.clamp(8_000, 384_000));
    let mut direct_path = vec![
        Biquad::highpass(fs, 42., 0.707),
        Biquad::peaking(fs, 2900., 0.85, 1.4),
        Biquad::high_shelf(fs, (7500_f64).min(fs * 0.44), 0.75, 0.8),
    ];
    let out = apply_biquad_chain(dry, &mut direct_path);
    enforce_editing_headroom(&out, 0.707).0
}

/// Analog: distinct modeled nonlinear circuit and close-miked capture path.
/// Uses 2x oversampled asymmetric triode/transformer soft saturation, dynamic
/// power-supply sag on transients, passive tone stack & output-transformer shaping,
/// and tight damped booth reflection. Adds ZERO synthetic 50/60 Hz hum or noise.
pub fn render_analog_circuit(dry: &[f32], rate: u32) -> Vec<f32> {
    let safe_rate = rate.clamp(8_000, 384_000);
    let fs = f64::from(safe_rate);
    let os_fs = fs * 2.0;
    // Input high-Z / grid-stopper pre-emphasis.
    let mut pre = vec![
        Biquad::highpass(fs, 62., 0.707),
        Biquad::peaking(fs, 1100., 0.9, 2.0),
    ];
    let pre_sig = apply_biquad_chain(dry, &mut pre);
    let (active_sq, active_n) = pre_sig.iter().fold((0.0_f64, 0_usize), |(sq, n), &v| {
        let fv = f64::from(v);
        if fv.is_finite() && fv.abs() > 1e-4 {
            (sq + fv * fv, n + 1)
        } else {
            (sq, n)
        }
    });
    let pre_rms = if active_n > 0 {
        (active_sq / active_n as f64).sqrt()
    } else {
        0.0
    };
    // Calibrate drive against signal RMS so silence stays exact 0 and normal notes sit
    // in the warm asymmetric knee without hard clipping.
    let drive = if pre_rms > 1e-6 {
        (0.28 / pre_rms).clamp(1.2, 5.5)
    } else {
        1.0
    };
    let dc_bias = 0.11_f64;
    let bias_offset = (dc_bias).tanh();

    // 2x oversampled asymmetric triode stage + dynamic B+ supply sag + output transformer.
    let mut aa_up = Biquad::lowpass(os_fs, fs * 0.43, 0.707);
    let mut aa_dn = Biquad::lowpass(os_fs, fs * 0.43, 0.707);
    let mut dc_block = Biquad::highpass(fs, 28., 0.707);
    let attack_a = (-1.0 / (0.012 * os_fs)).exp();
    let release_a = (-1.0 / (0.140 * os_fs)).exp();
    let mut sag_env = 0.0_f64;
    let mut prev_x = 0.0_f64;
    let mut sat = Vec::with_capacity(pre_sig.len());

    for &sample in &pre_sig {
        let cur_x = f64::from(sample);
        let pair = [0.5 * (prev_x + cur_x), cur_x];
        prev_x = cur_x;
        let mut out_s = 0.0;
        for &x_os in &pair {
            let x_filt = aa_up.process(x_os);
            let abs_x = (x_filt * drive).abs();
            let coeff = if abs_x > sag_env { attack_a } else { release_a };
            sag_env = coeff * sag_env + (1.0 - coeff) * abs_x;
            if !sag_env.is_finite() || sag_env < 1.0e-15 {
                sag_env = 0.0;
            }
            // Supply sag softly pulls gain down on strong transients (up to ~22%).
            let sag_gain = 1.0 / (1.0 + 0.32 * sag_env);
            let driven = x_filt * drive * sag_gain;
            // Asymmetric triode transfer: exact zero at driven == 0 (zero DC/hum on silence).
            let triode = ((driven + dc_bias).tanh() - bias_offset) / drive;
            // Subtle core hysteresis / transformer even-odd warmth.
            let xformer = triode * (1.0 - 0.10 * (triode * drive).abs().min(1.0));
            out_s = aa_dn.process(xformer);
        }
        sat.push(clean_f32(dc_block.process(out_s) as f32));
    }

    // Passive tone stack (slight mid scoop + transformer low-mid warmth + 4.4 kHz speaker rolloff).
    let mut post = vec![
        Biquad::peaking(fs, 175., 0.9, 2.2),
        Biquad::peaking(fs, 620., 1.1, -2.4),
        Biquad::peaking(fs, 2500., 1.3, 1.6),
        Biquad::lowpass(fs, (4600_f64).min(fs * 0.44), 0.78),
    ];
    let shaped = apply_biquad_chain(&sat, &mut post);

    // Close-miked damped booth capture (~0.32 m forward from speaker baffle).
    let booth = Setup {
        room: Room::Booth,
        mic: Mic::Cardioid,
        custom_dimensions: None,
        custom_materials: Some([Material::HeavyTreatment; 3]),
        offset: [0.04, 0.32, -0.02],
    };
    let captured = render(&shaped, safe_rate, booth);
    enforce_editing_headroom(&captured, 0.707).0
}

/// Enforce explicit human dry-review approval before rendering a capture variant.
pub fn render_guitar_variant_checked(
    review: DryReviewStatus,
    variant: ExportVariant,
    original: &[f32],
    cues: &crate::reperform::Performance,
) -> Result<Vec<f32>> {
    if review != DryReviewStatus::ApprovedByHuman {
        return Err(
            "Variant export blocked: dry performance is Not reviewed. No numerical score can approve the dry take; human listening review is required."
                .into(),
        );
    }
    render_guitar_variant(variant, original, cues)
}

/// Render a selected variant from the unchanged original and source-free cue packet.
/// `Expressive` alters performance cues BEFORE dry synthesis and Natural amp-to-mic capture.
pub fn render_guitar_variant(
    variant: ExportVariant,
    original: &[f32],
    cues: &crate::reperform::Performance,
) -> Result<Vec<f32>> {
    let rate = cues.rate();
    match variant {
        ExportVariant::Original => Ok(original.to_vec()),
        ExportVariant::Natural => {
            let dry = cues.synthesize_dry()?;
            Ok(render_natural_amp_mic(&dry, rate))
        }
        ExportVariant::Digital => {
            let dry = cues.synthesize_dry()?;
            Ok(render_digital_direct(&dry, rate))
        }
        ExportVariant::Analog => {
            let dry = cues.synthesize_dry()?;
            Ok(render_analog_circuit(&dry, rate))
        }
        ExportVariant::Expressive => {
            let expressive_cues = cues.apply_expressive_gestures()?;
            let dry = expressive_cues.synthesize_dry()?;
            Ok(render_natural_amp_mic(&dry, rate))
        }
    }
}
