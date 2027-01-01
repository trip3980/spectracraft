// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Isolated 972-microphone archive loader supporting `<= 24 KiB` per-transducer sharded JSON banks.

use super::Pattern;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transducer {
    Dynamic,
    SmallCondenser,
    LargeCondenser,
    Ribbon,
    BoundaryOmni,
}

impl Transducer {
    pub const ALL: [Self; 5] = [
        Self::Dynamic,
        Self::SmallCondenser,
        Self::LargeCondenser,
        Self::Ribbon,
        Self::BoundaryOmni,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dynamic => "Dynamic",
            Self::SmallCondenser => "Small-Diaphragm Condenser",
            Self::LargeCondenser => "Large-Diaphragm Condenser",
            Self::Ribbon => "Ribbon",
            Self::BoundaryOmni => "Measurement / Boundary Omni",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Dynamic => "Dynamic",
            Self::SmallCondenser => "Small Condenser",
            Self::LargeCondenser => "Large Condenser",
            Self::Ribbon => "Ribbon",
            Self::BoundaryOmni => "Boundary Omni",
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

    /// Parse `published_patterns` into the exact physical pickup patterns offered by this
    /// microphone setup, preserving canonical order and always including `self.pattern`.
    pub fn supported_patterns(&self) -> Vec<Pattern> {
        let mut mask = [false; 6];
        let mark = |m: &mut [bool; 6], pat: Pattern| {
            let idx = match pat {
                Pattern::Omni => 0,
                Pattern::WideCardioid => 1,
                Pattern::Cardioid => 2,
                Pattern::Supercardioid => 3,
                Pattern::Hypercardioid => 4,
                Pattern::Figure8 => 5,
            };
            m[idx] = true;
        };
        mark(&mut mask, self.pattern);
        if let Some(raw) = &self.published_patterns {
            for token in raw.split(['/', ',', ';']) {
                let norm = token.trim().to_ascii_lowercase();
                if norm.is_empty() {
                    continue;
                }
                if norm.contains("wide cardioid")
                    || norm.contains("wide_cardioid")
                    || norm.contains("subcardioid")
                {
                    mark(&mut mask, Pattern::WideCardioid);
                } else if norm.contains("supercardioid")
                    || norm.contains("super-cardioid")
                    || norm.contains("lobar")
                {
                    mark(&mut mask, Pattern::Supercardioid);
                } else if norm.contains("hypercardioid") || norm.contains("hyper-cardioid") {
                    mark(&mut mask, Pattern::Hypercardioid);
                } else if norm.contains("figure-8")
                    || norm.contains("figure 8")
                    || norm.contains("figure8")
                    || norm.contains("bidirectional")
                {
                    mark(&mut mask, Pattern::Figure8);
                } else if norm.contains("half-cardioid") || norm.contains("half cardioid") {
                    if self.transducer == Transducer::BoundaryOmni {
                        mark(&mut mask, self.pattern);
                    } else {
                        mark(&mut mask, Pattern::Cardioid);
                    }
                } else if norm.contains("cardioid") {
                    mark(&mut mask, Pattern::Cardioid);
                } else if norm.contains("omni") {
                    mark(&mut mask, Pattern::Omni);
                }
            }
        }
        let mut out = Vec::with_capacity(6);
        for (idx, &present) in mask.iter().enumerate() {
            if present {
                out.push(Pattern::ALL[idx]);
            }
        }
        if out.is_empty() {
            out.push(self.pattern);
        }
        out
    }

    pub fn supports_pattern(&self, candidate: Pattern) -> bool {
        self.supported_patterns().contains(&candidate)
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

use super::embedded_blobs::MIC_ARCHIVE_JSON;
static MIC_CATALOG_CACHE: OnceLock<Vec<MicEntry>> = OnceLock::new();

/// Full offline 972-microphone Mic Archive catalog from `capture-reference/mic-archive-972.json`.
/// Zero runtime network access; index 0 is preserved as the Shure SM7B repeatable baseline.
pub fn mic_catalog() -> Vec<MicEntry> {
    MIC_CATALOG_CACHE
        .get_or_init(|| {
            const PROV: &str = "Published specs/curves from Mic Archive (reference only — not a measured hardware IR); renderer applies modeled analytical polar + parametric class";
            let sharded_opt = [
                "vectracraft-mono/capture-reference/mic_banks",
                "capture-reference/mic_banks",
                "../../vectracraft-mono/capture-reference/mic_banks",
            ]
            .into_iter()
            .find_map(|d| super::source_bank::load_sharded_bank_json(std::path::Path::new(d), "mics"));
            let active_json = sharded_opt.as_deref().unwrap_or(MIC_ARCHIVE_JSON);
            let parsed: RawMicArchiveFile = match serde_json::from_str(active_json) {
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
