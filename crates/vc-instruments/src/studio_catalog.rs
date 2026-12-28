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
use std::sync::OnceLock;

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

#[derive(Clone, Debug, PartialEq)]
pub struct SourceRegenModel {
    pub model_id: String,
    pub model_label: String,
    pub family_kind: SourceRegenKind,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceEntry {
    pub id: String,
    pub name: String,
    pub category: SourceCategory,
    pub family: String,
    pub symbol: SourceSymbol,
    /// High-level synthesis model type hint ("string", "bowed", "voice", "wind", "brass", "membrane", "keyboard", "amp", "neutral").
    pub synthesis_model_hint: String,
    /// Published reference fundamental range (Hz). Informational only; NEVER filters or clamps cues.
    pub published_range_hz: Option<(f32, f32)>,
    /// Musical note compass corresponding to published fundamental range when pitched (e.g. "C2–A5").
    pub published_fundamental_notes: Option<String>,
    /// Published practical playing / overtone range (Hz). Informational only.
    pub published_practical_range_hz: Option<(f32, f32)>,
    pub spectral_regions: SpectralRegions,
    pub published_notes: String,
    pub source_references: Vec<String>,
    pub uncertainties: Vec<String>,
    pub radiation: SourceRadiation,
    pub regen_model: SourceRegenModel,
}

#[derive(Deserialize)]
struct RawSourceProfilesFile {
    sources: Vec<RawSourceProfileEntry>,
}

#[derive(Default, Deserialize)]
struct RawSpectralRegions {
    #[serde(default)]
    body_warmth_hz: Option<[f32; 2]>,
    #[serde(default)]
    presence_attack_hz: Option<[f32; 2]>,
    #[serde(default)]
    air_high_hz: Option<[f32; 2]>,
    #[serde(default)]
    formants_and_resonances_note: String,
}

#[derive(Deserialize)]
struct RawSourceRegenModel {
    model_id: String,
    model_label: String,
    family_kind: String,
    description: String,
}

#[derive(Deserialize)]
struct RawSourceProfileEntry {
    id: String,
    name: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    family: String,
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    radiation: String,
    #[serde(default)]
    synthesis_model_hint: Option<String>,
    #[serde(default)]
    published_range_hz: Option<[f32; 2]>,
    #[serde(default)]
    published_fundamental_notes: Option<String>,
    #[serde(default)]
    published_practical_range_hz: Option<[f32; 2]>,
    #[serde(default)]
    spectral_regions: RawSpectralRegions,
    #[serde(default)]
    published_notes: String,
    #[serde(default)]
    source_references: Vec<String>,
    #[serde(default)]
    uncertainties: Vec<String>,
    #[serde(default)]
    regen_model: Option<RawSourceRegenModel>,
}

fn parse_source_category(s: &str) -> SourceCategory {
    match s {
        "Instrument" => SourceCategory::Instrument,
        "Human" => SourceCategory::Human,
        _ => SourceCategory::Unknown,
    }
}

fn parse_source_symbol(s: &str) -> SourceSymbol {
    match s {
        "guitar" => SourceSymbol::Guitar,
        "amp" => SourceSymbol::Amp,
        "bowed" => SourceSymbol::Bowed,
        "wind" => SourceSymbol::Wind,
        "brass" => SourceSymbol::Brass,
        "percussion" => SourceSymbol::Percussion,
        "keyboard" => SourceSymbol::Keyboard,
        "voice" => SourceSymbol::Voice,
        "ensemble" => SourceSymbol::Ensemble,
        _ => SourceSymbol::Unknown,
    }
}

fn parse_source_radiation(s: &str) -> SourceRadiation {
    match s {
        "forward_wide" => SourceRadiation::ForwardWide,
        "forward_cardioid" => SourceRadiation::ForwardCardioid,
        "dipole_open_back" => SourceRadiation::DipoleOpenBack,
        "directional_bell" => SourceRadiation::DirectionalBell,
        _ => SourceRadiation::Omni,
    }
}

fn parse_regen_kind(s: &str) -> SourceRegenKind {
    match s {
        "plucked_electric" => SourceRegenKind::PluckedElectric,
        "plucked_acoustic" | "string" => SourceRegenKind::PluckedAcoustic,
        "plucked_bass" | "bass" => SourceRegenKind::PluckedBass,
        "bowed_low" | "bowed" => SourceRegenKind::BowedLow,
        "bowed_high" => SourceRegenKind::BowedHigh,
        "woodwind_flute" | "flute" => SourceRegenKind::WoodwindFlute,
        "woodwind_reed" | "wind" | "reed" => SourceRegenKind::WoodwindReed,
        "brass_bright" | "brass" => SourceRegenKind::BrassBright,
        "brass_warm" => SourceRegenKind::BrassWarm,
        "voice_male" => SourceRegenKind::VoiceMale,
        "voice_female" | "voice" => SourceRegenKind::VoiceFemale,
        "voice_ensemble" => SourceRegenKind::VoiceEnsemble,
        "keyboard_struck" | "keyboard" => SourceRegenKind::KeyboardStruck,
        "keyboard_organ" => SourceRegenKind::KeyboardOrgan,
        "percussion" | "membrane" => SourceRegenKind::Percussion,
        "amp_cabinet" | "amp" => SourceRegenKind::AmpCabinet,
        _ => SourceRegenKind::Neutral,
    }
}

static SOURCE_PROFILES_JSON: &str =
    include_str!("../../../vectracraft-mono/capture-reference/source-profiles-138.json");
static SOURCE_CATALOG_CACHE: OnceLock<Vec<SourceEntry>> = OnceLock::new();

/// Parse an extensible `capture-reference` source catalog JSON string into `Vec<SourceEntry>`.
/// Adding or correcting entries requires zero engine code changes beyond reloading the catalog.
pub fn parse_source_catalog_json(json: &str) -> Result<Vec<SourceEntry>, String> {
    let parsed: RawSourceProfilesFile =
        serde_json::from_str(json).map_err(|e| format!("Invalid source catalog JSON: {e}"))?;
    Ok(parsed
        .sources
        .into_iter()
        .map(|r| {
            let (regen_model, hint_from_kind) = match r.regen_model {
                Some(rm) => {
                    let fk = parse_regen_kind(&rm.family_kind);
                    (
                        SourceRegenModel {
                            model_id: rm.model_id,
                            model_label: rm.model_label,
                            family_kind: fk,
                            description: rm.description,
                        },
                        fk.model_type_hint().to_string(),
                    )
                }
                None => {
                    let hint_str = r
                        .synthesis_model_hint
                        .as_deref()
                        .unwrap_or("neutral")
                        .to_ascii_lowercase();
                    let fk = parse_regen_kind(&hint_str);
                    (
                        SourceRegenModel {
                            model_id: format!("hint_{hint_str}"),
                            model_label: format!("Guided {} Model", fk.model_type_hint()),
                            family_kind: fk,
                            description: fk.physics_constraint().plausibility_note.to_string(),
                        },
                        fk.model_type_hint().to_string(),
                    )
                }
            };
            let synthesis_model_hint = r
                .synthesis_model_hint
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(hint_from_kind);
            SourceEntry {
                id: r.id,
                name: r.name,
                category: parse_source_category(&r.category),
                family: if r.family.is_empty() {
                    "Uncategorized".to_string()
                } else {
                    r.family
                },
                symbol: parse_source_symbol(&r.symbol),
                synthesis_model_hint,
                published_range_hz: r.published_range_hz.map(|[a, b]| (a, b)),
                published_fundamental_notes: r.published_fundamental_notes,
                published_practical_range_hz: r.published_practical_range_hz.map(|[a, b]| (a, b)),
                spectral_regions: SpectralRegions {
                    body_warmth_hz: r.spectral_regions.body_warmth_hz.map(|[a, b]| (a, b)),
                    presence_attack_hz: r.spectral_regions.presence_attack_hz.map(|[a, b]| (a, b)),
                    air_high_hz: r.spectral_regions.air_high_hz.map(|[a, b]| (a, b)),
                    formants_and_resonances_note: if r
                        .spectral_regions
                        .formants_and_resonances_note
                        .is_empty()
                    {
                        "No narrow resonance peaks assumed; missing data left explicit.".into()
                    } else {
                        r.spectral_regions.formants_and_resonances_note
                    },
                },
                published_notes: r.published_notes,
                source_references: r.source_references,
                uncertainties: r.uncertainties,
                radiation: parse_source_radiation(&r.radiation),
                regen_model,
            }
        })
        .collect())
}

/// Reloadable offline catalog loader: checks `SPECTRAL_SOURCE_CATALOG_PATH` (or local
/// `capture-reference/source-profiles-138.json`) so adding/editing entries requires no recompile,
/// falling back cleanly to the compile-time embedded catalog with zero network calls.
pub fn load_source_catalog_from_disk_or_embedded() -> Vec<SourceEntry> {
    if let Ok(path) = std::env::var("SPECTRAL_SOURCE_CATALOG_PATH") {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(entries) = parse_source_catalog_json(&text) {
                if !entries.is_empty() {
                    return entries;
                }
            }
        }
    }
    for rel in [
        "vectracraft-mono/capture-reference/source-profiles-138.json",
        "capture-reference/source-profiles-138.json",
    ] {
        if let Ok(text) = std::fs::read_to_string(rel) {
            if let Ok(entries) = parse_source_catalog_json(&text) {
                if !entries.is_empty() {
                    return entries;
                }
            }
        }
    }
    source_catalog()
}

/// Canonical neutral/unspecified single-source catalog entry ID (index 0).
pub const DEFAULT_UNSPECIFIED_SOURCE_ID: &str = "unknown_unknown___unspecified_source";

/// Return the catalog index of the neutral `Unknown / Unspecified Source` entry (defaults to `0`).
/// Never guesses or defaults to a prototype instrument family such as guitar.
pub fn default_unspecified_source_index(sources: &[SourceEntry]) -> usize {
    sources
        .iter()
        .position(|s| s.id == DEFAULT_UNSPECIFIED_SOURCE_ID)
        .unwrap_or(0)
}

/// Locate a source entry and its index by canonical `id`.
pub fn find_source_by_id<'a>(
    sources: &'a [SourceEntry],
    id: &str,
) -> Option<(usize, &'a SourceEntry)> {
    sources.iter().enumerate().find(|(_, entry)| entry.id == id)
}

/// Validate an explicit `source_index` against the active source catalog without silently clamping
/// out-of-range indices to another instrument.
pub fn get_validated_source(
    sources: &[SourceEntry],
    index: usize,
) -> std::result::Result<&SourceEntry, String> {
    if sources.is_empty() {
        return Err("Source catalog is empty".to_string());
    }
    sources.get(index).ok_or_else(|| {
        format!(
            "source_index {index} out of bounds for source catalog of {} entries",
            sources.len()
        )
    })
}

/// Return distinct [`SourceCategory`] values present in `sources` in canonical catalog order.
pub fn catalog_categories(sources: &[SourceEntry]) -> Vec<SourceCategory> {
    let mut out = Vec::with_capacity(SourceCategory::ALL.len());
    for cat in SourceCategory::ALL {
        if sources.iter().any(|s| s.category == cat) {
            out.push(cat);
        }
    }
    out
}

/// Return distinct `family` names within `category` in first-appearance catalog order.
pub fn catalog_families_for_category(
    sources: &[SourceEntry],
    category: SourceCategory,
) -> Vec<String> {
    let mut families: Vec<String> = Vec::new();
    for entry in sources.iter().filter(|s| s.category == category) {
        if !families.iter().any(|f| f == &entry.family) {
            families.push(entry.family.clone());
        }
    }
    families
}

/// Return `(catalog_index, &SourceEntry)` pairs matching `(category, family)` in catalog order.
pub fn catalog_sources_for_category_and_family<'a>(
    sources: &'a [SourceEntry],
    category: SourceCategory,
    family: &str,
) -> Vec<(usize, &'a SourceEntry)> {
    sources
        .iter()
        .enumerate()
        .filter(|(_, s)| s.category == category && s.family == family)
        .collect()
}

/// Full offline 138-source frequency & resonance catalog from `capture-reference/source-profiles-138.json`.
/// Zero runtime network access; published ranges are reference only and never clamp cues.
pub fn source_catalog() -> Vec<SourceEntry> {
    SOURCE_CATALOG_CACHE
        .get_or_init(|| parse_source_catalog_json(SOURCE_PROFILES_JSON).unwrap_or_default())
        .clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transducer {
    Dynamic,
    SmallCondenser,
    LargeCondenser,
    Ribbon,
    BoundaryOmni,
}

impl Transducer {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dynamic => "Dynamic",
            Self::SmallCondenser => "Small-Diaphragm Condenser",
            Self::LargeCondenser => "Large-Diaphragm Condenser",
            Self::Ribbon => "Ribbon",
            Self::BoundaryOmni => "Measurement / Boundary Omni",
        }
    }
}

/// Underlying parametric renderer voicing shared by catalog families.
/// Explicitly NOT a measured unit impulse response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicRendererProfile {
    FlatIdeal,
    DynamicSm7Class,
    DynamicPresence57Class,
    SmallCondenserNeutral,
    LargeCondenserWarm,
    RibbonSmooth,
    BoundaryOmniFlat,
}

impl MicRendererProfile {
    pub fn id(self) -> &'static str {
        match self {
            Self::FlatIdeal => "ideal_flat_analytical",
            Self::DynamicSm7Class => "dynamic_sm7_class_approx",
            Self::DynamicPresence57Class => "dynamic_presence_approx",
            Self::SmallCondenserNeutral => "sd_condenser_neutral_approx",
            Self::LargeCondenserWarm => "ld_condenser_warm_approx",
            Self::RibbonSmooth => "ribbon_smooth_approx",
            Self::BoundaryOmniFlat => "omni_measurement_flat",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::FlatIdeal => "Flat on-axis response with ideal analytical polar equation.",
            Self::DynamicSm7Class => {
                "Parametric SM7-class approximation (55 Hz HPF, +1.2 dB @ 200 Hz, +1.9 dB @ 3.4 kHz, 10.5 kHz LPF)."
            }
            Self::DynamicPresence57Class => {
                "Parametric instrument dynamic approximation (70 Hz HPF, +2.8 dB @ 4.8 kHz presence, 11 kHz LPF)."
            }
            Self::SmallCondenserNeutral => {
                "Parametric neutral SDC approximation (30 Hz HPF, +0.7 dB @ 8 kHz air shelf)."
            }
            Self::LargeCondenserWarm => {
                "Parametric warm LDC approximation (35 Hz HPF, +1.1 dB @ 160 Hz, +1.5 dB @ 5.5 kHz)."
            }
            Self::RibbonSmooth => {
                "Parametric ribbon approximation (40 Hz HPF, +1.6 dB @ 180 Hz proximity warmth, 7.5 kHz gentle LPF)."
            }
            Self::BoundaryOmniFlat => {
                "Flat analytical omni pressure model (20 Hz HPF, flat to Nyquist)."
            }
        }
    }
}

/// Published off-axis polar attenuation summary recovered from Mic Archive spec-sheet plots.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PublishedOffaxisTable {
    pub freqs_hz: Vec<f32>,
    pub atten_90deg_db: Vec<f32>,
    pub atten_180deg_db: Vec<f32>,
}

/// Microphone catalog entry separating **Published Manufacturer / Mic Archive Reference Data**
/// from **Actual Renderer Model Parameters** (`pattern`, `renderer_profile`).
#[derive(Clone, Debug, PartialEq)]
pub struct MicEntry {
    pub id: String,
    pub brand: String,
    pub model: String,
    pub source_url: String,
    pub transducer: Transducer,
    /// Primary analytical polar pattern used by the renderer unless overridden by the user.
    pub pattern: Pattern,
    pub published_type: Option<String>,
    pub published_patterns: Option<String>,
    pub published_curves: Vec<String>,
    pub published_primary_curve: Option<String>,
    /// Digitized published on-axis frequency response points `[[hz, db], ...]` (reference display ONLY).
    pub published_fr_points: Vec<[f32; 2]>,
    pub published_offaxis: Option<PublishedOffaxisTable>,
    pub published_range_text: Option<String>,
    pub published_range_hz: Option<(f32, f32)>,
    pub published_sensitivity_dbv: Option<f32>,
    pub published_self_noise_dba: Option<f32>,
    pub published_max_spl_db: Option<f32>,
    pub published_impedance_ohm: Option<f32>,
    pub published_released_year: Option<u16>,
    pub published_measurement_dist_cm: Option<f32>,
    pub published_power: Option<String>,
    pub source_document: String,
    pub uncertainties: Vec<String>,
    pub renderer_profile: MicRendererProfile,
    pub curve_provenance: String,
    pub published_notes: String,
}

impl MicEntry {
    pub fn display_name(&self) -> String {
        format!("{} {} ({})", self.brand, self.model, self.pattern.label())
    }
    pub fn shared_model_explanation(&self) -> String {
        format!(
            "Modeled renderer profile '{}': {}. Published curves/specs are manufacturer reference only (not a measured hardware IR). Any entries sharing this renderer profile and '{}' polar pattern produce identical DSP unless room/position/aim differ.",
            self.renderer_profile.id(),
            self.renderer_profile.description(),
            self.pattern.label()
        )
    }
}

#[derive(Deserialize)]
struct RawMicArchiveFile {
    mics: Vec<RawMicArchiveEntry>,
}

#[derive(Deserialize)]
struct RawMicArchiveEntry {
    id: String,
    brand: String,
    model: String,
    source_url: String,
    summary: String,
    transducer: String,
    pattern: String,
    renderer_profile: String,
    published_type: Option<String>,
    published_patterns: Option<String>,
    #[serde(default)]
    published_curves: Vec<String>,
    published_primary_curve: Option<String>,
    #[serde(default)]
    published_fr_points: Vec<[f32; 2]>,
    published_offaxis: Option<PublishedOffaxisTable>,
    published_range_text: Option<String>,
    published_range_hz: Option<[f32; 2]>,
    published_sensitivity_dbv: Option<f32>,
    published_self_noise_dba: Option<f32>,
    published_max_spl_db: Option<f32>,
    published_impedance_ohm: Option<f32>,
    published_released_year: Option<u16>,
    published_measurement_dist_cm: Option<f32>,
    published_power: Option<String>,
    source_document: String,
    #[serde(default)]
    uncertainties: Vec<String>,
}

fn parse_transducer_key(s: &str) -> Transducer {
    match s {
        "dynamic" => Transducer::Dynamic,
        "ribbon" => Transducer::Ribbon,
        "large_condenser" => Transducer::LargeCondenser,
        "small_condenser" => Transducer::SmallCondenser,
        "boundary_omni" => Transducer::BoundaryOmni,
        _ => Transducer::SmallCondenser,
    }
}

fn parse_pattern_key(s: &str) -> Pattern {
    match s {
        "omni" => Pattern::Omni,
        "wide_cardioid" => Pattern::WideCardioid,
        "cardioid" => Pattern::Cardioid,
        "supercardioid" => Pattern::Supercardioid,
        "hypercardioid" => Pattern::Hypercardioid,
        "figure8" => Pattern::Figure8,
        _ => Pattern::Cardioid,
    }
}

fn parse_renderer_profile_key(s: &str) -> MicRendererProfile {
    match s {
        "flat_ideal" => MicRendererProfile::FlatIdeal,
        "dynamic_sm7_class" => MicRendererProfile::DynamicSm7Class,
        "dynamic_presence_57_class" => MicRendererProfile::DynamicPresence57Class,
        "ribbon_smooth" => MicRendererProfile::RibbonSmooth,
        "large_condenser_warm" => MicRendererProfile::LargeCondenserWarm,
        "small_condenser_neutral" => MicRendererProfile::SmallCondenserNeutral,
        "boundary_omni_flat" => MicRendererProfile::BoundaryOmniFlat,
        _ => MicRendererProfile::SmallCondenserNeutral,
    }
}

static MIC_ARCHIVE_JSON: &str =
    include_str!("../../../vectracraft-mono/capture-reference/mic-archive-972.json");
static MIC_CATALOG_CACHE: OnceLock<Vec<MicEntry>> = OnceLock::new();

/// Full offline 972-microphone Mic Archive catalog from `capture-reference/mic-archive-972.json`.
/// Zero runtime network access; index 0 is preserved as the Shure SM7B repeatable baseline.
pub fn mic_catalog() -> Vec<MicEntry> {
    MIC_CATALOG_CACHE
        .get_or_init(|| {
            const PROV: &str = "Published specs/curves from Mic Archive (reference only — not a measured hardware IR); renderer applies modeled analytical polar + parametric class";
            let parsed: RawMicArchiveFile = match serde_json::from_str(MIC_ARCHIVE_JSON) {
                Ok(v) => v,
                Err(_) => return Vec::new(),
            };
            parsed
                .mics
                .into_iter()
                .map(|r| MicEntry {
                    id: r.id,
                    brand: r.brand,
                    model: r.model,
                    source_url: r.source_url,
                    transducer: parse_transducer_key(&r.transducer),
                    pattern: parse_pattern_key(&r.pattern),
                    published_type: r.published_type,
                    published_patterns: r.published_patterns,
                    published_curves: r.published_curves,
                    published_primary_curve: r.published_primary_curve,
                    published_fr_points: r.published_fr_points,
                    published_offaxis: r.published_offaxis,
                    published_range_text: r.published_range_text,
                    published_range_hz: r.published_range_hz.map(|a| (a[0], a[1])),
                    published_sensitivity_dbv: r.published_sensitivity_dbv,
                    published_self_noise_dba: r.published_self_noise_dba,
                    published_max_spl_db: r.published_max_spl_db,
                    published_impedance_ohm: r.published_impedance_ohm,
                    published_released_year: r.published_released_year,
                    published_measurement_dist_cm: r.published_measurement_dist_cm,
                    published_power: r.published_power,
                    source_document: r.source_document,
                    uncertainties: r.uncertainties,
                    renderer_profile: parse_renderer_profile_key(&r.renderer_profile),
                    curve_provenance: PROV.to_owned(),
                    published_notes: r.summary,
                })
                .collect()
        })
        .clone()
}

/// Biot-JCA porous characterization parameters (porosity, airflow resistivity, tortuosity,
/// viscous/thermal characteristic lengths). Unmeasured fields remain explicitly `None`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BiotParameters {
    pub porosity: Option<f32>,
    pub airflow_resistivity_pa_s_m2: Option<f32>,
    pub tortuosity: Option<f32>,
    pub vcl_um: Option<f32>,
    pub tcl_um: Option<f32>,
    pub standard_ref: String,
    pub status: String,
}

impl Default for BiotParameters {
    fn default() -> Self {
        Self {
            porosity: None,
            airflow_resistivity_pa_s_m2: None,
            tortuosity: None,
            vcl_um: None,
            tcl_um: None,
            standard_ref: "ASTM E1050 / ISO 10534-2".to_owned(),
            status: "Not published — values not invented.".to_owned(),
        }
    }
}

/// Acoustic surface profile with raw 6-band absorption coefficients (125–4000 Hz),
/// effective passive absorption `alpha_eff = raw.clamp(0, 1)`, passive pressure
/// reflectance `sqrt(1 - alpha_eff)`, standards/assembly metadata, and Biot parameter slots.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub material_type: String,
    pub thickness_mm: Option<f32>,
    pub assembly: String,
    pub incidence: String,
    pub standard: String,
    pub response_kind: String,
    /// Raw octave-band absorption coefficients at [125, 250, 500, 1000, 2000, 4000] Hz.
    /// Published ASTM C423 random-incidence values may exceed 1.0 (diffraction edge effects);
    /// `pressure_reflectance` clamps each band to `[0.0, 1.0]` before computing `sqrt(1 - a)`.
    pub absorption_6band: [f32; 6],
    pub biot: BiotParameters,
    pub provenance: String,
    pub notes: String,
    pub uncertainties: Vec<String>,
}

impl SurfaceEntry {
    /// Effective absorption clamped to passive `[0.0, 1.0]` per octave band.
    /// Raw published ASTM C423 values remain intact in `absorption_6band`.
    pub fn effective_absorption(&self) -> [f64; 6] {
        self.absorption_6band.map(|a| {
            let v = f64::from(a);
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                1.0
            }
        })
    }
    /// Passive pressure reflectance per octave band `[125, 250, 500, 1000, 2000, 4000]` Hz:
    /// `sqrt(1.0 - effective_absorption)`.
    pub fn pressure_reflectance(&self) -> [f64; 6] {
        self.effective_absorption().map(|a| (1.0 - a).sqrt())
    }
    /// Oblique-incidence pressure reflectance per octave band `[125, 250, 500, 1000, 2000, 4000]` Hz.
    /// Uses Johnson-Champoux-Allard (JCA) porous impedance physics strictly when all required
    /// Biot parameters and thickness are published; falls back cleanly to published ASTM C423
    /// `pressure_reflectance()` otherwise (never invents unpublished parameters).
    pub fn oblique_pressure_reflectance(&self, incidence_rad: f64) -> [f64; 6] {
        let fallback = self.pressure_reflectance();
        std::array::from_fn(|b| {
            crate::acoustics_physics::jca_reflection_magnitude(
                BANDS_HZ[b],
                incidence_rad,
                self.thickness_mm,
                &self.biot,
            )
            .unwrap_or(fallback[b])
        })
    }
    /// Mean pressure reflectance across the 6 octave bands (for compact list display).
    pub fn mean_reflectance(&self) -> f64 {
        let r = self.pressure_reflectance();
        r.iter().sum::<f64>() / 6.0
    }
}

#[derive(Deserialize)]
struct RawMaterialsFile {
    materials: Vec<RawMaterialEntry>,
}

#[derive(Deserialize)]
struct RawMaterialEntry {
    id: String,
    name: String,
    category: String,
    material_type: String,
    thickness_mm: Option<f32>,
    assembly: String,
    incidence: String,
    standard: String,
    response_kind: String,
    raw_absorption_6band: [f32; 6],
    biot: BiotParameters,
    provenance: String,
    notes: String,
    #[serde(default)]
    uncertainties: Vec<String>,
}

static ACOUSTIC_MATERIALS_JSON: &str =
    include_str!("../../../vectracraft-mono/capture-reference/acoustic-materials-32.json");
static SURFACE_CATALOG_CACHE: OnceLock<Vec<SurfaceEntry>> = OnceLock::new();

/// 32 searchable room/field surface profiles loaded offline from `capture-reference/acoustic-materials-32.json`.
/// Zero runtime network access; preserves exact index order (`0..31`) for all room presets.
pub fn surface_catalog() -> Vec<SurfaceEntry> {
    SURFACE_CATALOG_CACHE
        .get_or_init(|| {
            let parsed: RawMaterialsFile = match serde_json::from_str(ACOUSTIC_MATERIALS_JSON) {
                Ok(v) => v,
                Err(_) => return Vec::new(),
            };
            parsed
                .materials
                .into_iter()
                .map(|m| SurfaceEntry {
                    id: m.id,
                    name: m.name,
                    category: m.category,
                    material_type: m.material_type,
                    thickness_mm: m.thickness_mm,
                    assembly: m.assembly,
                    incidence: m.incidence,
                    standard: m.standard,
                    response_kind: m.response_kind,
                    absorption_6band: m.raw_absorption_6band,
                    biot: m.biot,
                    provenance: m.provenance,
                    notes: m.notes,
                    uncertainties: m.uncertainties,
                })
                .collect()
        })
        .clone()
}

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
pub use self::rig_and_room::{MicAim, MicSlot, RoomPreset, StudioRig, FACE_LABELS};

#[cfg(test)]
mod tests;
