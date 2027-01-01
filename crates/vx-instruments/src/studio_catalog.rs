// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Native studio catalogs and 6-band virtual capture rig engine for VectraCraft.
//!
//! Offline `capture-reference` datasets embedded at compile time (zero runtime network access):
//! - 138 real acoustic source entries (Unknown, Instrument families, Human Male/Female/Other-Ensemble)
//! - 972 real microphones across 88 brands recovered from Mic Archive (`capture-reference/mic-archive-972.json`,
//!   939 with published frequency-response curves, 667 with published off-axis polar tables; ZERO invented
//!   specs; every entry separates published manufacturer data from the renderer's modeled polar + parametric class)
//! - 32 acoustic surface material profiles (`capture-reference/acoustic-materials-32.json`) with raw published
//!   6-band octave absorption (125–4000 Hz), clamped passive effective absorption `alpha_eff`, reflectance
//!   `sqrt(1 - alpha_eff)`, assembly/standard metadata, and explicit unfabricated Biot-JCA parameter slots
//! - Exact 6-band image-source acoustics across 6 independent room faces (`[-X, +X, -Y, +Y, floor, ceiling]`)
//!   using complementary 1-pole crossover splitting (unity sum when band gains are equal)
//! - Single SI metre coordinate system with lossless ruler unit conversion, chain-linkable room
//!   dimensions, multi-mic slots, and full 3D aim controls.

use serde::{Deserialize, Serialize};

pub const FEET_TO_METRES: f32 = 0.3048;

/// Reference microphone-to-source distance (0.40 m) where an on-axis unity omni microphone
/// has calibrated 0 dB direct sensitivity (inverse-distance 1/r attenuation is computed relative
/// to this reference distance in `Timing::Physical` capture mode).
pub const DIRECT_REF_DISTANCE_M: f64 = 0.40;

/// Octave-band centre frequencies (Hz) for 6-band surface reflection and DRR reporting.
pub const BANDS_HZ: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

/// Ideal-gas speed of sound in dry air (m/s) anchored at standard 343.0 m/s at 20 °C.
pub fn speed_of_sound_celsius(celsius: f64) -> f64 {
    let t = if celsius.is_finite() {
        celsius.clamp(-40.0, 60.0)
    } else {
        20.0
    };
    343.0 * ((t + 273.15) / 293.15).sqrt()
}

/// Convert MIDI note number to equal-temperament frequency in Hz (A4 = 69 = 440 Hz).
pub fn midi_to_hz(midi: f64) -> f64 {
    if !midi.is_finite() {
        return 440.0;
    }
    440.0 * 2.0_f64.powf((midi.clamp(-120.0, 240.0) - 69.0) / 12.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    Millimetres,
    Centimetres,
    Metres,
    Inches,
    Feet,
    Yards,
}

impl Unit {
    pub const ALL: [Self; 6] = [
        Self::Millimetres,
        Self::Centimetres,
        Self::Metres,
        Self::Inches,
        Self::Feet,
        Self::Yards,
    ];
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Centimetres => "cm",
            Self::Metres => "m",
            Self::Inches => "in",
            Self::Feet => "ft",
            Self::Yards => "yd",
        }
    }
    pub fn metres_per_unit(self) -> f32 {
        match self {
            Self::Millimetres => 0.001,
            Self::Centimetres => 0.01,
            Self::Metres => 1.0,
            Self::Inches => 0.0254,
            Self::Feet => FEET_TO_METRES,
            Self::Yards => 0.9144,
        }
    }
    pub fn from_metres(self, m: f32) -> f32 {
        m / self.metres_per_unit()
    }
    pub fn to_metres(self, v: f32) -> f32 {
        v * self.metres_per_unit()
    }
    pub fn decimals(self) -> usize {
        match self {
            Self::Millimetres => 0,
            Self::Centimetres | Self::Inches => 1,
            Self::Metres | Self::Feet | Self::Yards => 2,
        }
    }
    /// Clean human-friendly grid square size in metres for a given visible span.
    pub fn nice_grid_step_m(self, visible_span_m: f32) -> f32 {
        let safe_span = if visible_span_m.is_finite() {
            visible_span_m.clamp(0.1, 1.0e6)
        } else {
            1.0
        };
        let span_u = self.from_metres(safe_span);
        let raw = span_u / 8.0;
        let mag = 10_f32.powf(raw.max(1e-4).log10().floor());
        let norm = raw / mag;
        let step_u = if norm <= 1.5 {
            1.0 * mag
        } else if norm <= 3.0 {
            2.0 * mag
        } else if norm <= 7.0 {
            5.0 * mag
        } else {
            10.0 * mag
        };
        self.to_metres(step_u.max(0.01))
    }
}

/// First-order analytical microphone polar patterns (including Hypercardioid = 0.25).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    Omni,
    WideCardioid,
    Cardioid,
    Supercardioid,
    Hypercardioid,
    Figure8,
}

impl Pattern {
    pub const ALL: [Self; 6] = [
        Self::Omni,
        Self::WideCardioid,
        Self::Cardioid,
        Self::Supercardioid,
        Self::Hypercardioid,
        Self::Figure8,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Omni => "Omni",
            Self::WideCardioid => "Wide cardioid",
            Self::Cardioid => "Cardioid",
            Self::Supercardioid => "Supercardioid",
            Self::Hypercardioid => "Hypercardioid",
            Self::Figure8 => "Figure-8",
        }
    }
    /// First-order pattern coefficient `a` in `p(cos θ) = a + (1 - a) * cos θ`.
    pub fn alpha(self) -> f64 {
        match self {
            Self::Omni => 1.0,
            Self::WideCardioid => 0.70,
            Self::Cardioid => 0.50,
            Self::Supercardioid => 0.37,
            Self::Hypercardioid => 0.25,
            Self::Figure8 => 0.0,
        }
    }
    pub fn pressure(self, cos_theta: f64) -> f64 {
        let a = self.alpha();
        let c = if cos_theta.is_finite() {
            cos_theta.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        a + (1.0 - a) * c
    }
}

/// Optional 1D measured polar sample at `angle_deg` (0° = on-axis, 180° = rear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolarSample {
    pub angle_deg: f64,
    pub pressure: f64,
}

/// Directivity model for a receiver capsule: either ideal analytical or measured 1D samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Directivity {
    Ideal(Pattern),
    Measured1d(&'static [PolarSample]),
}

impl Directivity {
    /// Evaluate signed pressure sensitivity for `cos_theta`.
    /// For `Measured1d`, returns `None` if samples are empty or angle falls outside supplied range.
    pub fn pressure(self, cos_theta: f64) -> Option<f64> {
        let c = if cos_theta.is_finite() {
            cos_theta.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Ideal(p) => Some(p.pressure(c)),
            Self::Measured1d(samples) => {
                if samples.is_empty()
                    || samples
                        .iter()
                        .any(|s| !s.angle_deg.is_finite() || !s.pressure.is_finite())
                {
                    return None;
                }
                let deg = c.acos().to_degrees();
                if deg < samples.first()?.angle_deg || deg > samples.last()?.angle_deg {
                    return None;
                }
                for pair in samples.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    if deg >= a.angle_deg && deg <= b.angle_deg {
                        let span = (b.angle_deg - a.angle_deg).max(1e-9);
                        let t = (deg - a.angle_deg) / span;
                        let p = a.pressure + (b.pressure - a.pressure) * t;
                        return p.is_finite().then_some(p);
                    }
                }
                let last_p = samples.last()?.pressure;
                last_p.is_finite().then_some(last_p)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceCategory {
    Unknown,
    Instrument,
    Human,
}

impl SourceCategory {
    pub const ALL: [Self; 3] = [Self::Unknown, Self::Instrument, Self::Human];
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Instrument => "Instrument",
            Self::Human => "Human",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRadiation {
    Omni,
    ForwardWide,
    ForwardCardioid,
    DipoleOpenBack,
    DirectionalBell,
}

impl SourceRadiation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Omni => "Omnidirectional-like",
            Self::ForwardWide => "Forward-biased wide",
            Self::ForwardCardioid => "Forward cardioid-like",
            Self::DipoleOpenBack => "Dipole / open-back",
            Self::DirectionalBell => "Directional forward bell",
        }
    }
    /// Renderer outgoing amplitude gain as a function of cosine between forward (+Y) and ray.
    pub fn gain(self, cos_forward: f64) -> f64 {
        let c = if cos_forward.is_finite() {
            cos_forward.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Omni => 1.0,
            Self::ForwardWide => 0.78 + 0.22 * c,
            Self::ForwardCardioid => 0.58 + 0.42 * c,
            Self::DipoleOpenBack => 0.30 + 0.70 * c.abs(),
            Self::DirectionalBell => 0.42 + 0.58 * c.max(-0.5),
        }
    }
    pub fn directivity_alpha(self) -> f32 {
        match self {
            Self::Omni => 0.0,
            Self::ForwardWide => 0.22,
            Self::ForwardCardioid => 0.42,
            Self::DipoleOpenBack => 0.70,
            Self::DirectionalBell => 0.58,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceSymbol {
    Unknown,
    Guitar,
    Amp,
    Bowed,
    Wind,
    Brass,
    Percussion,
    Keyboard,
    Voice,
    Ensemble,
}

/// Broad published spectral character regions (reference only — never clamps cues).
#[derive(Clone, Debug, PartialEq)]
pub struct SpectralRegions {
    pub body_warmth_hz: Option<(f32, f32)>,
    pub presence_attack_hz: Option<(f32, f32)>,
    pub air_high_hz: Option<(f32, f32)>,
    pub formants_and_resonances_note: String,
}

/// Explicit parametric regeneration synthesis family used by `reperform::Performance::synthesize_dry_for_source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRegenKind {
    Neutral,
    PluckedElectric,
    PluckedAcoustic,
    PluckedBass,
    BowedLow,
    BowedHigh,
    WoodwindFlute,
    WoodwindReed,
    BrassBright,
    BrassWarm,
    VoiceMale,
    VoiceFemale,
    VoiceEnsemble,
    KeyboardStruck,
    KeyboardOrgan,
    Percussion,
    AmpCabinet,
}

/// Exact physical voicing constraints actively applied by `reperform::Performance::synthesize_dry_for_source`.
/// Separated cleanly from published reference data: informs plausible voicing & spectral contour
/// while keeping extracted performance cues (pitch, bends, slides, timing, atypical decay) authoritative.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourcePhysicsConstraint {
    pub attack_ms: f64,
    pub release_ms: f64,
    pub breath_texture_amount: f64,
    pub dynamic_brightness_amount: f64,
    pub harmonic_ceiling_hz: Option<f64>,
    pub resonance_contour_summary: &'static str,
    pub texture_mechanism: &'static str,
    pub plausibility_note: &'static str,
}

impl SourceRegenKind {
    /// Canonical machine identifier matching `capture-reference/sources.json`.
    pub const fn id_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::PluckedElectric => "plucked_electric",
            Self::PluckedAcoustic => "plucked_acoustic",
            Self::PluckedBass => "plucked_bass",
            Self::BowedLow => "bowed_low",
            Self::BowedHigh => "bowed_high",
            Self::WoodwindFlute => "woodwind_flute",
            Self::WoodwindReed => "woodwind_reed",
            Self::BrassBright => "brass_bright",
            Self::BrassWarm => "brass_warm",
            Self::VoiceMale => "voice_male",
            Self::VoiceFemale => "voice_female",
            Self::VoiceEnsemble => "voice_ensemble",
            Self::KeyboardStruck => "keyboard_struck",
            Self::KeyboardOrgan => "keyboard_organ",
            Self::Percussion => "percussion",
            Self::AmpCabinet => "amp_cabinet",
        }
    }

    /// Single source of truth for both Rust DSP synthesis and UI disclosure.
    pub const fn physics_constraint(self) -> SourcePhysicsConstraint {
        match self {
            Self::Neutral | Self::PluckedElectric => SourcePhysicsConstraint {
                attack_ms: 8.0,
                release_ms: 18.0,
                breath_texture_amount: 0.0,
                dynamic_brightness_amount: 0.0,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Neutral cue-calibrated modal string partials (no added body EQ)",
                texture_mechanism: "Pure cue-driven modal string excitation (no added breath/bow noise)",
                plausibility_note: "Follows cue mode weights and decay directly; never clamps pitch or bends.",
            },
            Self::PluckedAcoustic => SourcePhysicsConstraint {
                attack_ms: 5.0,
                release_ms: 18.0,
                breath_texture_amount: 0.004,
                dynamic_brightness_amount: 0.15,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Soundboard body +3.2 dB @ 185 Hz, box dip -2.4 dB @ 460 Hz, pick air +3.5 dB @ 3.6 kHz",
                texture_mechanism: "Subtle pick/string transient friction coupled to reference tonal fraction",
                plausibility_note: "Favors acoustic body & pick attack while preserving cue bends and atypical sustain.",
            },
            Self::PluckedBass => SourcePhysicsConstraint {
                attack_ms: 7.0,
                release_ms: 22.0,
                breath_texture_amount: 0.0,
                dynamic_brightness_amount: 0.08,
                harmonic_ceiling_hz: Some(3800.0),
                resonance_contour_summary: "Low fundamental body +4.5 dB @ 115 Hz, scoop -3.5 dB @ 1.4 kHz, lowpass 3.8 kHz",
                texture_mechanism: "Heavy-string modal decay (no added breath noise)",
                plausibility_note: "Suppresses implausible >3.8 kHz fizz while keeping performed pitch/slides exact.",
            },
            Self::BowedLow => SourcePhysicsConstraint {
                attack_ms: 26.0,
                release_ms: 32.0,
                breath_texture_amount: 0.014,
                dynamic_brightness_amount: 0.20,
                harmonic_ceiling_hz: Some(6200.0),
                resonance_contour_summary: "Wood cavity +5.2 dB @ 175 Hz, hollow dip -2.8 dB @ 650 Hz, bridge +2.4 dB @ 2.1 kHz, LP 6.2 kHz",
                texture_mechanism: "Bow-rosin friction band-limited texture coupled to reference tonal fraction",
                plausibility_note: "Bowed onset and cello/viola body contour; follows cue slides, vibrato, and decay.",
            },
            Self::BowedHigh => SourcePhysicsConstraint {
                attack_ms: 22.0,
                release_ms: 28.0,
                breath_texture_amount: 0.016,
                dynamic_brightness_amount: 0.22,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Body +2.6 dB @ 320 Hz, bridge hill +4.8 dB @ 2.8 kHz, bow sheen +2.2 dB @ 6 kHz",
                texture_mechanism: "Bow-hair friction coupled to reference tonal fraction",
                plausibility_note: "Upper bowed-string projection without overriding unusual cue dynamics or pitch.",
            },
            Self::WoodwindFlute => SourcePhysicsConstraint {
                attack_ms: 24.0,
                release_ms: 26.0,
                breath_texture_amount: 0.024,
                dynamic_brightness_amount: 0.10,
                harmonic_ceiling_hz: Some(7500.0),
                resonance_contour_summary: "Air-column warmth +2.0 dB @ 480 Hz, embouchure breath +2.8 dB @ 4.8 kHz, LP 7.5 kHz",
                texture_mechanism: "Air-jet breath aspiration coupled to reference tonal fraction",
                plausibility_note: "Smooth air-column partials + breath jet; never forces notes into flute compass.",
            },
            Self::WoodwindReed => SourcePhysicsConstraint {
                attack_ms: 18.0,
                release_ms: 24.0,
                breath_texture_amount: 0.012,
                dynamic_brightness_amount: 0.18,
                harmonic_ceiling_hz: Some(6500.0),
                resonance_contour_summary: "Bore +2.2 dB @ 260 Hz, reed formant +4.6 dB @ 1.65 kHz, lowpass 6.5 kHz",
                texture_mechanism: "Reed air-column turbulence coupled to reference tonal fraction",
                plausibility_note: "Reed formant emphasis with upper rolloff; cue phrasing and pitch remain authoritative.",
            },
            Self::BrassBright => SourcePhysicsConstraint {
                attack_ms: 12.0,
                release_ms: 22.0,
                breath_texture_amount: 0.006,
                dynamic_brightness_amount: 0.35,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Tight low -1.8 dB @ 240 Hz, bell brilliance +5.2 dB @ 2.2 kHz & +3.0 dB @ 4.2 kHz",
                texture_mechanism: "Dynamic brass harmonic bloom + subtle lip/air onset",
                plausibility_note: "Louder cues open brighter brass partials while preserving exact cue envelope.",
            },
            Self::BrassWarm => SourcePhysicsConstraint {
                attack_ms: 18.0,
                release_ms: 26.0,
                breath_texture_amount: 0.005,
                dynamic_brightness_amount: 0.20,
                harmonic_ceiling_hz: Some(4200.0),
                resonance_contour_summary: "Horn warmth +4.0 dB @ 280 Hz, mid +2.0 dB @ 1.3 kHz, smooth bell lowpass 4.2 kHz",
                texture_mechanism: "Warm brass dynamic harmonic bloom + mild breath onset",
                plausibility_note: "Rolls off implausible harsh >4.2 kHz harmonics while keeping cues intact.",
            },
            Self::VoiceMale => SourcePhysicsConstraint {
                attack_ms: 20.0,
                release_ms: 30.0,
                breath_texture_amount: 0.016,
                dynamic_brightness_amount: 0.12,
                harmonic_ceiling_hz: Some(8000.0),
                resonance_contour_summary: "Chest +3.2 dB @ 160 Hz; vocal formants 500 / 1350 / 2700 Hz; lowpass 8.0 kHz",
                texture_mechanism: "Glottal breath aspiration coupled to reference tonal fraction",
                plausibility_note: "Male vocal formant contour + breath; never forces pitch or erases vocal quirks.",
            },
            Self::VoiceFemale => SourcePhysicsConstraint {
                attack_ms: 22.0,
                release_ms: 30.0,
                breath_texture_amount: 0.018,
                dynamic_brightness_amount: 0.12,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Low trim -5.5 dB @ 160 Hz; vocal formants 680 / 1650 / 3150 Hz + 6 kHz air",
                texture_mechanism: "Glottal breath aspiration coupled to reference tonal fraction",
                plausibility_note: "Upper vocal formant contour; preserves low/out-of-range cues as performed.",
            },
            Self::VoiceEnsemble => SourcePhysicsConstraint {
                attack_ms: 24.0,
                release_ms: 34.0,
                breath_texture_amount: 0.015,
                dynamic_brightness_amount: 0.10,
                harmonic_ceiling_hz: Some(8500.0),
                resonance_contour_summary: "Blended choir formants 580 / 1500 / 3000 Hz, smooth air lowpass 8.5 kHz",
                texture_mechanism: "Soft choral breath texture coupled to reference tonal fraction",
                plausibility_note: "Broad ensemble formant contour while strictly following mono performance cues.",
            },
            Self::KeyboardStruck => SourcePhysicsConstraint {
                attack_ms: 6.0,
                release_ms: 22.0,
                breath_texture_amount: 0.0,
                dynamic_brightness_amount: 0.18,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Soundboard +2.6 dB @ 220 Hz, hammer presence +2.8 dB @ 2.5 kHz",
                texture_mechanism: "Hammer-struck string modal partials (no added breath)",
                plausibility_note: "Struck-string voicing that STILL follows cue bends/slides/sustain if performed.",
            },
            Self::KeyboardOrgan => SourcePhysicsConstraint {
                attack_ms: 10.0,
                release_ms: 18.0,
                breath_texture_amount: 0.004,
                dynamic_brightness_amount: 0.05,
                harmonic_ceiling_hz: Some(6000.0),
                resonance_contour_summary: "Pipe/drawbar mid +3.4 dB @ 900 Hz, smooth lowpass 6.0 kHz",
                texture_mechanism: "Subtle pipe-chiff air texture coupled to reference tonal fraction",
                plausibility_note: "Steady organ harmonic contour without overriding cue dynamics or bends.",
            },
            Self::Percussion => SourcePhysicsConstraint {
                attack_ms: 3.0,
                release_ms: 16.0,
                breath_texture_amount: 0.012,
                dynamic_brightness_amount: 0.25,
                harmonic_ceiling_hz: None,
                resonance_contour_summary: "Shell fundamental +3.2 dB @ 190 Hz, stick transient +4.2 dB @ 3.6 kHz",
                texture_mechanism: "Fast stick/mallet transient texture coupled to reference tonal fraction",
                plausibility_note: "Crisp strike voicing while still following cue pitch and atypical sustain envelopes.",
            },
            Self::AmpCabinet => SourcePhysicsConstraint {
                attack_ms: 7.0,
                release_ms: 18.0,
                breath_texture_amount: 0.0,
                dynamic_brightness_amount: 0.16,
                harmonic_ceiling_hz: Some(4700.0),
                resonance_contour_summary: "Cabinet thump +3.2 dB @ 130 Hz, speaker midrange +4.4 dB @ 1.75 kHz, cone rolloff 4.7 kHz",
                texture_mechanism: "Electric string + guitar-speaker cone filtering (no added breath)",
                plausibility_note: "Suppresses implausible >4.7 kHz fizz typical of raw DI while keeping cue expression.",
            },
        }
    }
}

impl SourceRegenKind {
    /// High-level synthesis model type hint (string, bowed, voice, wind, brass, membrane, keyboard, amp, neutral).
    pub const fn model_type_hint(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::PluckedElectric | Self::PluckedAcoustic | Self::PluckedBass => "string",
            Self::BowedLow | Self::BowedHigh => "bowed",
            Self::WoodwindFlute | Self::WoodwindReed => "wind",
            Self::BrassBright | Self::BrassWarm => "brass",
            Self::VoiceMale | Self::VoiceFemale | Self::VoiceEnsemble => "voice",
            Self::KeyboardStruck | Self::KeyboardOrgan => "keyboard",
            Self::Percussion => "membrane",
            Self::AmpCabinet => "amp",
        }
    }
}

mod embedded_blobs;
mod mic_bank;
mod source_bank;
mod surface_bank;
pub use self::mic_bank::*;
pub use self::source_bank::*;
pub use self::surface_bank::*;

mod capture_6band;
mod rig_and_room;
#[cfg(test)]
use self::capture_6band::SixBandSplit;
pub use self::capture_6band::{
    capture_paths_6band, render_capture_6band, render_capture_6band_with_tail, CapturePath6,
    CapturePlan6, Timing,
};
#[cfg(test)]
use self::rig_and_room::GridDirection;
pub use self::rig_and_room::{MicAim, MicAimPreset, MicSlot, RoomPreset, StudioRig, FACE_LABELS};

#[cfg(test)]
mod tests;
