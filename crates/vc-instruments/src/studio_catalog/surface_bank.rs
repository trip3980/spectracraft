// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Isolated 32-material ASTM C423 & Biot-JCA acoustic surface bank.

use super::BANDS_HZ;
use serde::Deserialize;
use std::sync::OnceLock;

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

use super::embedded_blobs::ACOUSTIC_MATERIALS_JSON;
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
