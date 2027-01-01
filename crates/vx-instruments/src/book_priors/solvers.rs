// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Unified pure-Rust physical equation and room-immune sample-ingestion solvers backing `CATALOG_204`.
//!
//! Combines nineteen scale-mapped piano engines (Rigaud 2013, Fletcher 1964, Weinreich 1977,
//! University of Iowa Steinway Model B calibration), human singing-voice source-filter solvers
//! (Fant LF 1995, Sundberg 2003, Prame 1994/1997, Miller & Titze 2009), electric pickup RLC
//! transfer functions (Zollner & Lemme), Topfer (1833) pipe-organ scaling, and Law-23
//! Constructive Vector Re-Bodying target projection.

use super::{InstrumentBookPrior, PhysicalDispersionLaw, RebodyVectorTargets};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Number of tracked concert-grand harmonics per calibrated note anchor.
pub const N_PIANO_PARTIALS: usize = 16;

/// Nineteen specific grand, studio, upright, historical, and electric-grand piano scale engines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PianoModelPreset {
    SteinwayModelD274,
    SteinwayModelB211Uiowa,
    SteinwayModelO180,
    SteinwayModelM170,
    SteinwayK52VertegrandUpright,
    Boesendorfer290Imperial97Key,
    Boesendorfer225SemiConcert92Key,
    FazioliF308FourPedalConcert,
    YamahaCfxConcert275,
    YamahaC7xStudio227,
    YamahaU3StudioUpright131,
    YamahaB1CompactUpright109,
    BluethnerModel1Aliquot280,
    BechsteinD282Concert,
    ShigeruKawaiSkEx278,
    Pleyel1843ChopinRomantic,
    Broadwood1817Fortepiano,
    FeltRailMutedSpinetUpright,
    YamahaCp80PiezoElectricGrand,
}

/// Physical scale, two-asymptote Fletcher inharmonicity, soundboard crossover, and unison geometry.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PianoScaleParameters {
    pub model: PianoModelPreset,
    pub scale_length_cm: f64,
    pub lowest_midi_key: u8,
    pub highest_midi_key: u8,
    pub concert_a4_hz: f64,
    pub treble_slope_st: f64,
    pub treble_intercept_yt: f64,
    pub bass_slope_sb: f64,
    pub bass_intercept_yb: f64,
    pub soundboard_crossover_hz: f64,
    pub treble_railsback_top_cents: f64,
    pub has_aliquot_fourth_string: bool,
    pub trichord_detune_cents: [f64; 3],
    pub trichord_weights: [f64; 3],
}

impl Default for PianoScaleParameters {
    fn default() -> Self {
        Self::for_model(PianoModelPreset::SteinwayModelB211Uiowa)
    }
}

impl PianoScaleParameters {
    /// Returns verified scale and Rigaud-Fletcher asymptotes for any of the nineteen piano models.
    #[allow(clippy::approx_constant)]
    pub const fn for_model(model: PianoModelPreset) -> Self {
        match model {
            PianoModelPreset::SteinwayModelD274 => Self::build(
                model,
                274.0,
                (21, 108),
                440.0,
                (0.0924, -13.82, -0.0855, -6.05),
                (1050.0, 26.5, false, 0.92),
            ),
            PianoModelPreset::SteinwayModelB211Uiowa => Self::build(
                model,
                211.0,
                (21, 108),
                440.0,
                (0.0926, -13.64, -0.0847, -5.82),
                (1100.0, 28.0, false, 1.00),
            ),
            PianoModelPreset::SteinwayModelO180 => Self::build(
                model,
                180.0,
                (21, 108),
                440.0,
                (0.0928, -13.42, -0.0835, -5.48),
                (1180.0, 30.5, false, 1.08),
            ),
            PianoModelPreset::SteinwayModelM170 => Self::build(
                model,
                170.0,
                (21, 108),
                440.0,
                (0.0930, -13.28, -0.0830, -5.35),
                (1220.0, 31.5, false, 1.12),
            ),
            PianoModelPreset::SteinwayK52VertegrandUpright => Self::build(
                model,
                132.0,
                (21, 108),
                440.0,
                (0.0932, -13.05, -0.0820, -5.05),
                (1280.0, 33.0, false, 1.20),
            ),
            PianoModelPreset::Boesendorfer290Imperial97Key => Self::build(
                model,
                290.0,
                (12, 108),
                440.0,
                (0.0920, -13.92, -0.0862, -6.18),
                (980.0, 24.5, false, 0.68),
            ),
            PianoModelPreset::Boesendorfer225SemiConcert92Key => Self::build(
                model,
                225.0,
                (17, 108),
                440.0,
                (0.0924, -13.72, -0.0852, -5.92),
                (1030.0, 26.5, false, 0.72),
            ),
            PianoModelPreset::FazioliF308FourPedalConcert => Self::build(
                model,
                308.0,
                (21, 108),
                442.0,
                (0.0918, -14.01, -0.0868, -6.28),
                (1020.0, 23.5, false, 0.78),
            ),
            PianoModelPreset::YamahaCfxConcert275 => Self::build(
                model,
                275.0,
                (21, 108),
                440.0,
                (0.0925, -13.80, -0.0854, -6.00),
                (1160.0, 27.5, false, 1.12),
            ),
            PianoModelPreset::YamahaC7xStudio227 => Self::build(
                model,
                227.0,
                (21, 108),
                440.0,
                (0.0927, -13.55, -0.0845, -5.72),
                (1240.0, 29.0, false, 1.18),
            ),
            PianoModelPreset::YamahaU3StudioUpright131 => Self::build(
                model,
                131.0,
                (21, 108),
                440.0,
                (0.0933, -13.02, -0.0818, -5.00),
                (1320.0, 33.5, false, 1.25),
            ),
            PianoModelPreset::YamahaB1CompactUpright109 => Self::build(
                model,
                109.0,
                (21, 108),
                440.0,
                (0.0939, -12.82, -0.0806, -4.72),
                (1390.0, 36.0, false, 1.45),
            ),
            PianoModelPreset::BluethnerModel1Aliquot280 => Self::build(
                model,
                280.0,
                (21, 108),
                440.0,
                (0.0922, -13.84, -0.0856, -6.08),
                (1040.0, 26.0, true, 0.88),
            ),
            PianoModelPreset::BechsteinD282Concert => Self::build(
                model,
                282.0,
                (21, 108),
                440.0,
                (0.0923, -13.85, -0.0858, -6.10),
                (1060.0, 26.0, false, 0.82),
            ),
            PianoModelPreset::ShigeruKawaiSkEx278 => Self::build(
                model,
                278.0,
                (21, 108),
                440.0,
                (0.0924, -13.83, -0.0855, -6.04),
                (1080.0, 26.8, false, 0.90),
            ),
            PianoModelPreset::Pleyel1843ChopinRomantic => Self::build(
                model,
                225.0,
                (24, 103),
                435.0,
                (0.0910, -14.15, -0.0825, -5.95),
                (1380.0, 18.0, false, 1.40),
            ),
            PianoModelPreset::Broadwood1817Fortepiano => Self::build(
                model,
                195.0,
                (29, 96),
                430.0,
                (0.0906, -14.22, -0.0815, -5.85),
                (1480.0, 16.0, false, 1.55),
            ),
            PianoModelPreset::FeltRailMutedSpinetUpright => Self::build(
                model,
                98.0,
                (21, 108),
                440.0,
                (0.0945, -12.65, -0.0795, -4.45),
                (920.0, 38.0, false, 1.95),
            ),
            PianoModelPreset::YamahaCp80PiezoElectricGrand => Self::build(
                model,
                129.0,
                (21, 108),
                440.0,
                (0.0938, -12.88, -0.0805, -4.60),
                (1850.0, 35.0, false, 0.82),
            ),
        }
    }

    const fn build(
        model: PianoModelPreset,
        scale_length_cm: f64,
        key_span: (u8, u8),
        concert_a4_hz: f64,
        rigaud: (f64, f64, f64, f64),
        voicing: (f64, f64, bool, f64),
    ) -> Self {
        Self {
            model,
            scale_length_cm,
            lowest_midi_key: key_span.0,
            highest_midi_key: key_span.1,
            concert_a4_hz,
            treble_slope_st: rigaud.0,
            treble_intercept_yt: rigaud.1,
            bass_slope_sb: rigaud.2,
            bass_intercept_yb: rigaud.3,
            soundboard_crossover_hz: voicing.0,
            treble_railsback_top_cents: voicing.1,
            has_aliquot_fourth_string: voicing.2,
            trichord_detune_cents: [-0.95 * voicing.3, 0.0, 1.05 * voicing.3],
            trichord_weights: [0.31, 0.40, 0.29],
        }
    }

    /// Two-asymptote Fletcher inharmonicity `B_book(m)` across `lowest_midi_key..=highest_midi_key`.
    #[inline]
    pub fn predicted_inharmonicity_b(&self, midi_note: u8) -> f64 {
        let lo = self.lowest_midi_key.min(self.highest_midi_key);
        let hi = self.lowest_midi_key.max(self.highest_midi_key);
        let m = f64::from(midi_note.clamp(lo, hi));
        let raw = (self.treble_slope_st * m + self.treble_intercept_yt).exp()
            + (self.bass_slope_sb * m + self.bass_intercept_yb).exp();
        if raw.is_finite() && raw > 0.0 {
            raw.clamp(1.0e-7, 0.25)
        } else {
            0.000_4
        }
    }

    /// Total active strings per key, including Bluethner's fourth sympathetic Aliquot string above G4.
    #[inline]
    pub fn total_strings_for_key(&self, midi_note: u8) -> u8 {
        let struck = match midi_note {
            0..=28 => 1,
            29..=33 => 2,
            _ => 3,
        };
        if self.has_aliquot_fourth_string && midi_note >= 67 {
            struck + 1
        } else {
            struck
        }
    }

    /// Model-specific Railsback stretch baseline in cents relative to `concert_a4_hz` 12-TET.
    #[inline]
    pub fn model_railsback_cents(&self, midi_note: u8) -> f64 {
        let lo = self.lowest_midi_key.min(self.highest_midi_key);
        let hi = self.lowest_midi_key.max(self.highest_midi_key);
        let m = f64::from(midi_note.clamp(lo, hi));
        let top = if self.treble_railsback_top_cents.is_finite() {
            self.treble_railsback_top_cents.clamp(-60.0, 60.0)
        } else {
            28.0
        };
        if m <= 69.0 {
            let bass_span = (69.0 - f64::from(lo)).max(12.0);
            -0.75 * top * ((69.0 - m) / bass_span).powi(2)
        } else {
            top * ((m - 69.0) / 39.0).powi(2)
        }
    }
}

/// Calibrated University of Iowa Steinway & Sons Model B note anchor across pp, mf, and ff.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SteinwayCalibratedNote {
    pub midi_note: u8,
    pub f0_hz: f64,
    pub railsback_cents: f64,
    pub inharmonicity_b: f64,
    pub decay_fast_db_per_s: f64,
    pub decay_slow_db_per_s: f64,
    pub rel_db_pp: [f32; N_PIANO_PARTIALS],
    pub rel_db_mf: [f32; N_PIANO_PARTIALS],
    pub rel_db_ff: [f32; N_PIANO_PARTIALS],
}

/// Eighteen-recording University of Iowa Steinway Model B calibration anchors (Do-Re-Mi-Fa-Sol-La).
#[allow(clippy::approx_constant)]
pub const STEINWAY_B_UIOWA_ANCHORS: [SteinwayCalibratedNote; 6] = [
    SteinwayCalibratedNote {
        midi_note: 60,
        f0_hz: 261.5084,
        railsback_cents: -0.78,
        inharmonicity_b: 0.000_387,
        decay_fast_db_per_s: 31.21,
        decay_slow_db_per_s: 2.40,
        rel_db_pp: [
            0.0, -22.28, -31.63, -30.64, -45.59, -42.78, -52.70, -59.55, -63.47, -63.75, -68.09,
            -61.20, -66.77, -77.67, -76.16, -72.05,
        ],
        rel_db_mf: [
            0.0, -12.13, -7.94, -17.20, -15.76, -16.67, -19.82, -40.02, -42.48, -50.90, -48.30,
            -50.62, -53.18, -65.13, -64.22, -67.49,
        ],
        rel_db_ff: [
            0.0, -10.21, -12.08, -17.34, -17.93, -17.50, -18.69, -30.71, -20.75, -27.14, -29.79,
            -40.24, -31.34, -41.22, -35.97, -45.57,
        ],
    },
    SteinwayCalibratedNote {
        midi_note: 62,
        f0_hz: 293.7068,
        railsback_cents: 0.25,
        inharmonicity_b: 0.000_434,
        decay_fast_db_per_s: 18.68,
        decay_slow_db_per_s: 6.11,
        rel_db_pp: [
            0.0, -3.19, -16.07, -19.27, -31.84, -43.87, -46.67, -57.51, -56.19, -57.58, -62.56,
            -61.13, -66.75, -60.82, -68.12, -65.09,
        ],
        rel_db_mf: [
            0.0, 4.57, -6.70, -3.69, -7.22, -15.91, -25.01, -30.88, -46.79, -60.04, -55.34, -58.72,
            -71.43, -58.54, -76.76, -67.00,
        ],
        rel_db_ff: [
            0.0, 7.34, -5.85, -1.51, -4.98, -11.86, -14.85, -17.45, -31.44, -31.04, -37.32, -42.29,
            -52.29, -34.54, -56.41, -45.23,
        ],
    },
    SteinwayCalibratedNote {
        midi_note: 64,
        f0_hz: 330.1803,
        railsback_cents: 2.90,
        inharmonicity_b: 0.000_465,
        decay_fast_db_per_s: 29.63,
        decay_slow_db_per_s: 6.43,
        rel_db_pp: [
            0.0, -19.91, -13.70, -21.25, -45.03, -48.70, -57.11, -70.35, -70.10, -70.99, -77.48,
            -71.30, -75.71, -72.66, -65.42, -77.73,
        ],
        rel_db_mf: [
            0.0, -3.96, -6.28, -6.37, -28.36, -34.06, -23.72, -39.99, -53.80, -53.90, -62.33,
            -62.32, -67.86, -64.38, -72.13, -77.51,
        ],
        rel_db_ff: [
            0.0, -7.44, -4.86, -4.88, -17.43, -29.18, -19.88, -24.00, -32.72, -34.75, -40.36,
            -39.15, -49.92, -37.75, -53.78, -51.83,
        ],
    },
    SteinwayCalibratedNote {
        midi_note: 65,
        f0_hz: 350.0027,
        railsback_cents: 3.83,
        inharmonicity_b: 0.000_456,
        decay_fast_db_per_s: 32.00,
        decay_slow_db_per_s: 5.02,
        rel_db_pp: [
            0.0, -26.23, -18.49, -28.06, -34.24, -45.56, -50.30, -66.79, -62.21, -75.18, -78.19,
            -71.81, -79.38, -72.55, -80.44, -64.90,
        ],
        rel_db_mf: [
            0.0, -18.72, -9.11, -17.58, -27.03, -30.61, -25.52, -38.09, -60.41, -74.79, -68.94,
            -71.69, -78.53, -73.10, -79.48, -65.50,
        ],
        rel_db_ff: [
            0.0, -13.27, -10.11, -17.28, -23.70, -21.86, -23.58, -28.31, -38.48, -45.35, -61.54,
            -54.93, -67.14, -48.13, -72.72, -72.79,
        ],
    },
    SteinwayCalibratedNote {
        midi_note: 67,
        f0_hz: 392.9022,
        railsback_cents: 4.00,
        inharmonicity_b: 0.000_486,
        decay_fast_db_per_s: 24.95,
        decay_slow_db_per_s: 3.10,
        rel_db_pp: [
            0.0, -19.68, -27.10, -28.56, -39.63, -61.54, -54.79, -67.46, -78.93, -72.97, -79.40,
            -72.82, -79.52, -80.23, -82.12, -77.24,
        ],
        rel_db_mf: [
            0.0, -16.37, -20.87, -12.26, -20.88, -29.32, -33.75, -38.87, -56.70, -61.16, -87.08,
            -79.96, -84.50, -83.32, -85.74, -84.67,
        ],
        rel_db_ff: [
            0.0, -12.59, -19.87, -14.35, -19.76, -25.97, -30.81, -31.70, -53.33, -44.52, -77.80,
            -84.94, -88.70, -88.12, -89.61, -92.11,
        ],
    },
    SteinwayCalibratedNote {
        midi_note: 69,
        f0_hz: 440.5198,
        railsback_cents: 2.04,
        inharmonicity_b: 0.000_727,
        decay_fast_db_per_s: 32.00,
        decay_slow_db_per_s: 3.03,
        rel_db_pp: [
            0.0, -19.54, -23.77, -39.82, -40.05, -54.41, -39.19, -57.77, -57.38, -63.55, -62.70,
            -59.24, -56.49, -64.25, -66.32, -65.90,
        ],
        rel_db_mf: [
            0.0, 0.23, -10.11, -25.78, -34.42, -37.02, -33.80, -43.79, -62.25, -70.79, -74.07,
            -71.47, -74.54, -77.55, -78.63, -77.18,
        ],
        rel_db_ff: [
            0.0, -0.79, -9.66, -15.74, -25.82, -23.78, -24.40, -33.44, -43.02, -44.12, -50.35,
            -53.46, -70.44, -73.48, -70.50, -77.43,
        ],
    },
];

/// ISO 18431-1 five-term flat-top window weight for amplitude-accurate partial peak ingestion.
#[inline]
pub fn flattop_window_weight(index: usize, len: usize) -> f64 {
    if len <= 1 {
        return 1.0;
    }
    let idx = index.min(len - 1);
    let x = 2.0 * PI * (idx as f64) / ((len - 1) as f64);
    0.215_578_95 - 0.416_631_58 * x.cos() + 0.277_263_158 * (2.0 * x).cos()
        - 0.083_578_947 * (3.0 * x).cos()
        + 0.006_947_368 * (4.0 * x).cos()
}

/// Room-immune piano sample ingestion solver clamping pitch and Fletcher `B` to Rigaud/Railsback bounds.
pub fn estimate_book_guided_piano_f0_and_b(
    midi_note: u8,
    scale: &PianoScaleParameters,
    observations: &[(usize, f64, f64)],
) -> (f64, f64, f64) {
    let a4 = if scale.concert_a4_hz.is_finite() && scale.concert_a4_hz > 0.0 {
        scale.concert_a4_hz.clamp(200.0, 880.0)
    } else {
        440.0
    };
    let f_et = a4 * 2.0_f64.powf((f64::from(midi_note) - 69.0) / 12.0);
    let b_prior = scale.predicted_inharmonicity_b(midi_note);
    let c_prior = scale.model_railsback_cents(midi_note);
    let fallback = (f_et * 2.0_f64.powf(c_prior / 1200.0), c_prior, b_prior);

    let mut s_w = 0.0_f64;
    let mut s_x = 0.0_f64;
    let mut s_xx = 0.0_f64;
    let mut s_y = 0.0_f64;
    let mut s_xy = 0.0_f64;
    let mut used = 0_usize;

    for &(k, f_hz, rel_db) in observations {
        if k == 0
            || k > 128
            || !rel_db.is_finite()
            || rel_db < -38.0
            || !f_hz.is_finite()
            || !(10.0..=96_000.0).contains(&f_hz)
        {
            continue;
        }
        let kf = k as f64;
        let x = kf * kf;
        let y = (f_hz / kf).powi(2);
        let w = 10.0_f64.powf(rel_db.min(36.0) / 25.0);
        s_w += w;
        s_x += w * x;
        s_xx += w * x * x;
        s_y += w * y;
        s_xy += w * x * y;
        used += 1;
    }

    let det = s_w * s_xx - s_x * s_x;
    if used < 4 || !det.is_finite() || det.abs() <= 1e-12 {
        return fallback;
    }

    let raw_f0_sq = (s_xx * s_y - s_x * s_xy) / det;
    if !raw_f0_sq.is_finite() {
        return fallback;
    }
    let f0_sq = raw_f0_sq.max((f_et * 0.98).powi(2));
    let b_raw = (s_w * s_xy - s_x * s_y) / (det * f0_sq);
    let cents_raw = 1200.0 * (f0_sq.sqrt() / f_et).log2();
    if !b_raw.is_finite() || !cents_raw.is_finite() {
        return fallback;
    }
    let (c_min, c_max) = if (55..=74).contains(&midi_note) {
        (-6.0, 4.5)
    } else {
        (-36.0, 42.0)
    };
    let cents_guarded = (0.80 * cents_raw + 0.20 * c_prior).clamp(c_min, c_max);
    let f0_final = f_et * 2.0_f64.powf(cents_guarded / 1200.0);
    let b_final = (0.75 * b_raw + 0.25 * b_prior).clamp(0.65 * b_prior, 1.85 * b_prior);
    (f0_final, cents_guarded, b_final)
}

/// Adapts the calibrated UIowa Steinway Model B note table to any of the nineteen selectable piano presets.
pub fn lookup_piano_note_for_model(
    midi_note: u8,
    model: PianoModelPreset,
) -> SteinwayCalibratedNote {
    let scale = PianoScaleParameters::for_model(model);
    let mut best = STEINWAY_B_UIOWA_ANCHORS[0];
    let mut best_dist = midi_note.abs_diff(best.midi_note);
    for entry in STEINWAY_B_UIOWA_ANCHORS {
        let d = midi_note.abs_diff(entry.midi_note);
        if d < best_dist {
            best = entry;
            best_dist = d;
        }
    }
    let a4_safe = if scale.concert_a4_hz.is_finite() && scale.concert_a4_hz > 0.0 {
        scale.concert_a4_hz
    } else {
        440.0
    };
    let target_railsback_cents = scale.model_railsback_cents(midi_note);
    let f_et = a4_safe * 2.0_f64.powf((f64::from(midi_note) - 69.0) / 12.0);
    best.f0_hz = f_et * 2.0_f64.powf(target_railsback_cents / 1200.0);
    best.inharmonicity_b = scale.predicted_inharmonicity_b(midi_note);
    best.railsback_cents = target_railsback_cents;
    let scale_sustain = (211.0 / scale.scale_length_cm).clamp(0.68, 1.65);
    best.decay_fast_db_per_s *= scale_sustain.sqrt();
    best.decay_slow_db_per_s *= scale_sustain;
    best.midi_note = midi_note;
    best
}

/// Allocation-free synthesis of dry trichord/Aliquot piano strings with Weinreich double-decay.
pub fn render_piano_dry_strings(
    prior: &SteinwayCalibratedNote,
    scale: &PianoScaleParameters,
    velocity_0_to_1: f64,
    hold_duration_s: f64,
    sample_rate_hz: f64,
    out_buffer: &mut [f64],
) {
    out_buffer.fill(0.0);
    if !sample_rate_hz.is_finite()
        || !(1.0..=1_000_000.0).contains(&sample_rate_hz)
        || !prior.f0_hz.is_finite()
        || !(5.0..=24_000.0).contains(&prior.f0_hz)
        || out_buffer.is_empty()
    {
        return;
    }

    let vel = if velocity_0_to_1.is_finite() {
        velocity_0_to_1.clamp(0.02, 1.0)
    } else {
        0.5
    };
    let hold_s = if hold_duration_s.is_finite() {
        hold_duration_s.clamp(0.0, 3600.0)
    } else {
        0.25
    };
    let b_safe = if prior.inharmonicity_b.is_finite() {
        prior.inharmonicity_b.clamp(0.0, 0.25)
    } else {
        0.000_4
    };
    let dec_fast = if prior.decay_fast_db_per_s.is_finite() {
        prior.decay_fast_db_per_s.clamp(0.0, 200.0)
    } else {
        28.0
    };
    let dec_slow = if prior.decay_slow_db_per_s.is_finite() {
        prior.decay_slow_db_per_s.clamp(0.0, 200.0)
    } else {
        3.0
    };
    let amp_vel = 0.14 + 0.86 * vel.powf(1.35);
    let alpha_fast = dec_fast / 8.685_889_6;
    let alpha_slow = dec_slow / 8.685_889_6;
    let n_total = out_buffer.len();
    let n_taper = ((0.045 * sample_rate_hz) as usize).min(n_total / 4).max(1);
    let aliquot_active = scale.has_aliquot_fourth_string && prior.midi_note >= 67;

    for (k_idx, ((&db_pp, &db_mf), &db_ff)) in prior
        .rel_db_pp
        .iter()
        .zip(prior.rel_db_mf.iter())
        .zip(prior.rel_db_ff.iter())
        .enumerate()
    {
        let k = (k_idx + 1) as f64;
        let fk_base = k * prior.f0_hz * (1.0 + b_safe * k * k).sqrt();
        if !fk_base.is_finite() || fk_base >= sample_rate_hz * 0.44 {
            break;
        }
        let safe_pp = if db_pp.is_finite() {
            f64::from(db_pp).clamp(-120.0, 24.0)
        } else {
            -80.0
        };
        let safe_mf = if db_mf.is_finite() {
            f64::from(db_mf).clamp(-120.0, 24.0)
        } else {
            -80.0
        };
        let safe_ff = if db_ff.is_finite() {
            f64::from(db_ff).clamp(-120.0, 24.0)
        } else {
            -80.0
        };
        let rel_db = if vel <= 0.55 {
            let u = vel / 0.55;
            (1.0 - u) * safe_pp + u * safe_mf
        } else {
            let u = (vel - 0.55) / 0.45;
            (1.0 - u) * safe_mf + u * safe_ff
        };
        let aliquot_boost = if aliquot_active && k_idx % 2 == 1 {
            1.14
        } else {
            1.0
        };
        let gain_k = 0.24 * aliquot_boost * amp_vel * 10.0_f64.powf(rel_db / 20.0);
        let damp_fast = alpha_fast * (1.0 + 0.038 * k.powf(1.48));
        let damp_slow = alpha_slow * (1.0 + 0.020 * k.powf(1.35));
        let tau_att = ((0.0026 - 0.0019 * vel) / k.sqrt()).max(0.0003);

        for (i, out_s) in out_buffer.iter_mut().enumerate() {
            let t = (i as f64) / sample_rate_hz;
            let attack = 1.0 - (-t / tau_att).exp();
            let mut env = attack * (0.68 * (-damp_fast * t).exp() + 0.32 * (-damp_slow * t).exp());
            if t > hold_s {
                let dt = t - hold_s;
                env *= (-(11.5 + 1.3 * k) * dt - 18.0 * dt * dt).exp();
            }
            if i + n_taper >= n_total {
                let rem = (i + n_taper - n_total) as f64 / (n_taper as f64);
                env *= 0.5 * (1.0 + (PI * rem).cos());
            }
            let mut tri_sum = 0.0;
            for (&dc, &weight) in scale
                .trichord_detune_cents
                .iter()
                .zip(scale.trichord_weights.iter())
            {
                let safe_dc = if dc.is_finite() {
                    dc.clamp(-50.0, 50.0)
                } else {
                    0.0
                };
                let safe_w = if weight.is_finite() {
                    weight.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let fk_s = fk_base * 2.0_f64.powf(safe_dc / 1200.0);
                tri_sum += safe_w * (2.0 * PI * fk_s * t + 0.17 * k + 0.41 * safe_dc).sin();
            }
            let contrib = gain_k * env * tri_sum;
            if contrib.is_finite() && contrib.abs() >= 1.0e-15 {
                *out_s += contrib;
            }
        }
    }
    for out_s in out_buffer.iter_mut() {
        if !out_s.is_finite() || out_s.abs() < 1.0e-15 {
            *out_s = 0.0;
        }
    }
}

/// Singing and studio vocal delivery archetypes governing Miller-Titze resonance tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VocalRegisterStyle {
    ClassicalSoprano,
    ClassicalTenorBaritone,
    ContemporaryBelt,
    StudioModal,
    StudioBreathy,
}

/// Physiological bounds from Fant (1995), Sundberg (2003), Prame (1994/1997), and Titze (2009).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VocalBookBounds {
    pub rd_min: f64,
    pub rd_max: f64,
    pub rd_pressed: f64,
    pub rd_modal: f64,
    pub rd_breathy: f64,
    pub singers_formant_gain_per_spl_db: f64,
    pub vibrato_rate_min_hz: f64,
    pub vibrato_rate_mean_hz: f64,
    pub vibrato_rate_max_hz: f64,
    pub vibrato_pre_release_accel_ratio: f64,
    pub vibrato_extent_min_cents: f64,
    pub vibrato_extent_max_cents: f64,
}

impl Default for VocalBookBounds {
    fn default() -> Self {
        Self {
            rd_min: 0.30,
            rd_max: 2.70,
            rd_pressed: 0.55,
            rd_modal: 1.00,
            rd_breathy: 1.95,
            singers_formant_gain_per_spl_db: 1.65,
            vibrato_rate_min_hz: 5.2,
            vibrato_rate_mean_hz: 6.0,
            vibrato_rate_max_hz: 6.8,
            vibrato_pre_release_accel_ratio: 1.12,
            vibrato_extent_min_cents: 20.0,
            vibrato_extent_max_cents: 150.0,
        }
    }
}

/// Raw vocal frame observation extracted prior to book-guided regularization.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VocalFrameObservation {
    pub f0_hz: f64,
    pub neutral_f1_hz: f64,
    pub estimated_spl_db: f64,
    pub measured_tilt_db_per_oct: f64,
    pub singers_band_rel_db: f64,
    pub vibrato_rate_hz: Option<f64>,
    pub vibrato_extent_cents: Option<f64>,
}

/// Sanitized physical vocal parameters ready for Constructive Vector Re-Bodying.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct IngestedVocalState {
    pub f0_hz: f64,
    pub lf_rd: f64,
    pub lf_return_phase_ra: f64,
    pub return_corner_fa_hz: f64,
    pub open_quotient_oq: f64,
    pub target_f1_hz: f64,
    pub singers_formant_target_db: f64,
    pub vibrato_rate_hz: f64,
    pub vibrato_release_rate_hz: f64,
    pub vibrato_extent_cents: f64,
}

impl VocalBookBounds {
    #[inline]
    fn sanitized_rd_range(&self) -> (f64, f64, f64) {
        let a = if self.rd_min.is_finite() {
            self.rd_min.clamp(0.10, 5.0)
        } else {
            0.30
        };
        let b = if self.rd_max.is_finite() {
            self.rd_max.clamp(0.10, 5.0)
        } else {
            2.70
        };
        let lo = a.min(b);
        let hi = a.max(b);
        let modal = if self.rd_modal.is_finite() {
            self.rd_modal.clamp(lo, hi)
        } else {
            1.00_f64.clamp(lo, hi)
        };
        (lo, hi, modal)
    }

    #[inline]
    fn clamp_rd(&self, rd: f64) -> f64 {
        let (lo, hi, modal) = self.sanitized_rd_range();
        if rd.is_finite() {
            rd.clamp(lo, hi)
        } else {
            modal
        }
    }

    /// Gunnar Fant (1995) normalized return-phase duration `R_a = (-1 + 4.8 * R_d) / 100`.
    #[inline]
    pub fn lf_return_phase_ra(&self, rd: f64) -> f64 {
        let r = self.clamp_rd(rd);
        ((-1.0 + 4.8 * r) / 100.0).clamp(0.004, 0.130)
    }

    /// Glottal return-phase corner frequency `f_a = f0 / (2 * pi * R_a)`.
    #[inline]
    pub fn lf_return_corner_hz(&self, f0_hz: f64, rd: f64) -> f64 {
        let f0 = if f0_hz.is_finite() && f0_hz > 0.0 {
            f0_hz.clamp(55.0, 1760.0)
        } else {
            220.0
        };
        f0 / (2.0 * PI * self.lf_return_phase_ra(rd))
    }

    /// Maps clamped `R_d` monotonically onto glottal spectral tilt in dB per octave.
    #[inline]
    pub fn lf_spectral_tilt_db_per_oct(&self, rd: f64) -> f64 {
        -6.1 - 4.55 * self.clamp_rd(rd)
    }

    /// Computes Miller and Titze first-formant tracking (`F1 ~= f0` soprano, `F1 ~= 2*f0` belt).
    #[inline]
    pub fn target_f1_resonance_hz(
        &self,
        style: VocalRegisterStyle,
        f0_hz: f64,
        neutral_f1_hz: f64,
    ) -> f64 {
        let f0 = if f0_hz.is_finite() && f0_hz > 0.0 {
            f0_hz.clamp(60.0, 1600.0)
        } else {
            220.0
        };
        let base_f1 = if neutral_f1_hz.is_finite() && neutral_f1_hz > 0.0 {
            neutral_f1_hz.clamp(250.0, 900.0)
        } else {
            500.0
        };
        match style {
            VocalRegisterStyle::ClassicalSoprano => {
                if f0 > 480.0 || 1.03 * f0 > base_f1 {
                    (1.03 * f0).clamp(base_f1, 1280.0)
                } else {
                    base_f1
                }
            }
            VocalRegisterStyle::ContemporaryBelt => (2.03 * f0).clamp(550.0, 1180.0),
            VocalRegisterStyle::ClassicalTenorBaritone => {
                if 2.0 * f0 > base_f1 {
                    base_f1.clamp(470.0, 620.0)
                } else {
                    base_f1
                }
            }
            VocalRegisterStyle::StudioModal | VocalRegisterStyle::StudioBreathy => {
                if f0 > base_f1 {
                    (1.02 * f0).clamp(base_f1, 1100.0)
                } else {
                    base_f1
                }
            }
        }
    }
}

/// Regularizes noisy vocal frame observations against Fant, Sundberg, Prame, and Titze laws.
pub fn estimate_book_guided_vocal_state(
    bounds: &VocalBookBounds,
    style: VocalRegisterStyle,
    nominal_rd: f64,
    obs: &VocalFrameObservation,
) -> IngestedVocalState {
    let (rd_lo, rd_hi, rd_modal) = bounds.sanitized_rd_range();
    let f0_hz = if obs.f0_hz.is_finite() && obs.f0_hz > 0.0 {
        obs.f0_hz.clamp(60.0, 1600.0)
    } else {
        220.0
    };
    let nominal_rd = if nominal_rd.is_finite() {
        nominal_rd.clamp(rd_lo, rd_hi)
    } else {
        rd_modal
    };
    let neutral_f1_hz = if obs.neutral_f1_hz.is_finite() && obs.neutral_f1_hz > 0.0 {
        obs.neutral_f1_hz
    } else {
        500.0
    };
    let estimated_spl_db = if obs.estimated_spl_db.is_finite() {
        obs.estimated_spl_db.clamp(50.0, 110.0)
    } else {
        70.0
    };
    let rd_from_tilt = if obs.measured_tilt_db_per_oct.is_finite() {
        ((-6.1 - obs.measured_tilt_db_per_oct) / 4.55).clamp(rd_lo, rd_hi)
    } else {
        nominal_rd
    };
    let lf_rd = (0.70 * rd_from_tilt + 0.30 * nominal_rd).clamp(rd_lo, rd_hi);
    let lf_return_phase_ra = bounds.lf_return_phase_ra(lf_rd);
    let return_corner_fa_hz = bounds.lf_return_corner_hz(f0_hz, lf_rd);
    let open_quotient_oq = (0.36 + 0.22 * lf_rd).clamp(0.38, 0.96);
    let target_f1_hz = bounds.target_f1_resonance_hz(style, f0_hz, neutral_f1_hz);

    let effort_above_70 = (estimated_spl_db - 70.0).max(0.0);
    let style_scale = match style {
        VocalRegisterStyle::ClassicalTenorBaritone => 1.00,
        VocalRegisterStyle::ContemporaryBelt => 0.78,
        VocalRegisterStyle::ClassicalSoprano => 0.55,
        VocalRegisterStyle::StudioModal => 0.45,
        VocalRegisterStyle::StudioBreathy => 0.20,
    };
    let sf_gain = if bounds.singers_formant_gain_per_spl_db.is_finite() {
        bounds.singers_formant_gain_per_spl_db.clamp(1.0, 3.5)
    } else {
        1.65
    };
    let book_sf_db = style_scale * (effort_above_70 * (sf_gain - 1.0)).min(22.0);
    let measured_sf_excess = if obs.singers_band_rel_db.is_finite() {
        (obs.singers_band_rel_db + 22.0).clamp(0.0, 24.0)
    } else {
        book_sf_db
    };
    let singers_formant_target_db = 0.65 * measured_sf_excess + 0.35 * book_sf_db;

    let v_rate_a = if bounds.vibrato_rate_min_hz.is_finite() {
        bounds.vibrato_rate_min_hz.clamp(2.0, 12.0)
    } else {
        5.2
    };
    let v_rate_b = if bounds.vibrato_rate_max_hz.is_finite() {
        bounds.vibrato_rate_max_hz.clamp(2.0, 12.0)
    } else {
        6.8
    };
    let (v_rate_lo, v_rate_hi) = (v_rate_a.min(v_rate_b), v_rate_a.max(v_rate_b));
    let v_rate_mean = if bounds.vibrato_rate_mean_hz.is_finite() {
        bounds.vibrato_rate_mean_hz.clamp(v_rate_lo, v_rate_hi)
    } else {
        6.0_f64.clamp(v_rate_lo, v_rate_hi)
    };
    let vibrato_rate_hz = obs
        .vibrato_rate_hz
        .filter(|v| v.is_finite())
        .map_or(v_rate_mean, |v| v.clamp(v_rate_lo, v_rate_hi));
    let accel = if bounds.vibrato_pre_release_accel_ratio.is_finite() {
        bounds.vibrato_pre_release_accel_ratio.clamp(0.8, 1.5)
    } else {
        1.12
    };
    let vibrato_release_rate_hz = (vibrato_rate_hz * accel).min(7.6);
    let v_ext_a = if bounds.vibrato_extent_min_cents.is_finite() {
        bounds.vibrato_extent_min_cents.clamp(0.0, 400.0)
    } else {
        20.0
    };
    let v_ext_b = if bounds.vibrato_extent_max_cents.is_finite() {
        bounds.vibrato_extent_max_cents.clamp(0.0, 400.0)
    } else {
        150.0
    };
    let (v_ext_lo, v_ext_hi) = (v_ext_a.min(v_ext_b), v_ext_a.max(v_ext_b));
    let vibrato_extent_cents = obs
        .vibrato_extent_cents
        .filter(|v| v.is_finite())
        .map_or(55.0_f64.clamp(v_ext_lo, v_ext_hi), |v| {
            v.clamp(v_ext_lo, v_ext_hi)
        });

    IngestedVocalState {
        f0_hz,
        lf_rd,
        lf_return_phase_ra,
        return_corner_fa_hz,
        open_quotient_oq,
        target_f1_hz,
        singers_formant_target_db,
        vibrato_rate_hz,
        vibrato_release_rate_hz,
        vibrato_extent_cents,
    }
}

/// Predicts physical partial frequencies `f_k` in Hz for any of the 204 selectable instruments.
pub fn predict_partial_frequencies_hz(prior: &InstrumentBookPrior, f0_hz: f64) -> Vec<f64> {
    let fallback_f0 = if prior.f0_range_hz.0.is_finite() && prior.f0_range_hz.0 > 0.0 {
        prior.f0_range_hz.0.clamp(10.0, 24_000.0)
    } else {
        220.0
    };
    let base = if f0_hz.is_finite() && f0_hz > 0.0 {
        f0_hz.clamp(10.0, 24_000.0)
    } else {
        fallback_f0
    };
    match prior.dispersion {
        PhysicalDispersionLaw::ScaleMappedPiano(preset) => {
            let scale = PianoScaleParameters::for_model(preset);
            let midi_approx = (69.0 + 12.0 * (base / scale.concert_a4_hz.max(20.0)).log2())
                .round()
                .clamp(
                    f64::from(scale.lowest_midi_key),
                    f64::from(scale.highest_midi_key),
                ) as u8;
            let b_key = scale.predicted_inharmonicity_b(midi_approx);
            prior
                .overtone_ratios
                .iter()
                .filter(|&&k| k.is_finite() && k > 0.0 && k <= 1.0e6)
                .map(|&k| (base * k * (1.0 + b_key * k * k).sqrt()).min(1.0e11))
                .collect()
        }
        PhysicalDispersionLaw::StiffStringFletcher(b_mid) => {
            let b_safe = if b_mid.is_finite() {
                b_mid.clamp(0.0, 0.25)
            } else {
                0.0
            };
            prior
                .overtone_ratios
                .iter()
                .filter(|&&k| k.is_finite() && k > 0.0 && k <= 1.0e6)
                .map(|&k| (base * k * (1.0 + b_safe * k * k).sqrt()).min(1.0e11))
                .collect()
        }
        _ => prior
            .overtone_ratios
            .iter()
            .filter(|&&r| r.is_finite() && r > 0.0 && r <= 1.0e6)
            .map(|&r| (base * r).min(1.0e11))
            .collect(),
    }
}

/// Translates any selected `InstrumentBookPrior` into Law-23 Constructive Vector Re-Bodying targets.
pub fn compute_rebody_vector_targets(
    prior: &InstrumentBookPrior,
    f0_hz: f64,
    dynamic_0_to_1: f64,
) -> RebodyVectorTargets {
    let f_a = if prior.f0_range_hz.0.is_finite() && prior.f0_range_hz.0 > 0.0 {
        prior.f0_range_hz.0.clamp(10.0, 24_000.0)
    } else {
        80.0
    };
    let f_b = if prior.f0_range_hz.1.is_finite() && prior.f0_range_hz.1 > 0.0 {
        prior.f0_range_hz.1.clamp(10.0, 24_000.0)
    } else {
        4200.0
    };
    let (f_lo, f_hi) = (f_a.min(f_b), f_a.max(f_b));
    let raw_f0 = if f0_hz.is_finite() && f0_hz > 0.0 {
        f0_hz
    } else {
        f_lo
    };
    let clamped_f0 = raw_f0.clamp((f_lo * 0.85).max(10.0), (f_hi * 1.15).min(24_000.0));
    let dyn_norm = if dynamic_0_to_1.is_finite() {
        dynamic_0_to_1.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let raw_partials = predict_partial_frequencies_hz(prior, clamped_f0);
    let mut expected_partials_hz = [0.0_f64; 8];
    let active_partial_count = raw_partials.len().min(8);
    for (dst, &src) in expected_partials_hz
        .iter_mut()
        .zip(raw_partials.iter().take(8))
    {
        *dst = src;
    }

    let base_warmth = prior
        .modal_or_formant_hz
        .first()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(clamped_f0);
    let warmth_foundation_hz = match prior.dispersion {
        PhysicalDispersionLaw::GlottalSourceFilterLf(_rd, style) => VocalBookBounds::default()
            .target_f1_resonance_hz(style, clamped_f0, base_warmth)
            .clamp(120.0, 1180.0),
        _ => base_warmth.clamp(45.0, 680.0),
    };
    let presence_bridge_hill_hz = if prior.characteristic_cutoff_or_peak_hz.is_finite() {
        prior.characteristic_cutoff_or_peak_hz.clamp(480.0, 6500.0)
    } else {
        1950.0
    };
    let bloom = if prior.dynamic_bloom_db_per_oct.is_finite() {
        prior.dynamic_bloom_db_per_oct.clamp(-24.0, 24.0)
    } else {
        0.0
    };
    let dynamic_upper_tilt_boost_db = (dyn_norm - 0.35) * bloom;
    let capture_tail_decay_db_per_s = if prior.decay_fast_slow_db_per_s.1.is_finite() {
        prior.decay_fast_slow_db_per_s.1.clamp(0.65, 200.0)
    } else {
        3.5
    };

    RebodyVectorTargets {
        expected_partials_hz,
        active_partial_count,
        warmth_foundation_hz,
        presence_bridge_hill_hz,
        dynamic_upper_tilt_boost_db,
        capture_tail_decay_db_per_s,
    }
}

/// Manfred Zollner and Helmuth Lemme second-order loaded magnetic-pickup transfer gain in dB.
#[inline]
pub fn electric_pickup_rlc_response_db(freq_hz: f64, peak_hz: f64, loaded_q: f64) -> f64 {
    let safe_freq = if freq_hz.is_finite() && freq_hz > 0.0 {
        freq_hz.clamp(1.0, 96_000.0)
    } else {
        1000.0
    };
    let safe_peak = if peak_hz.is_finite() && peak_hz > 0.0 {
        peak_hz.clamp(200.0, 24_000.0)
    } else {
        2400.0
    };
    let u = safe_freq / safe_peak;
    let q = if loaded_q.is_finite() {
        loaded_q.clamp(0.35, 8.0)
    } else {
        1.0
    };
    let denom_sq = (1.0 - u * u).powi(2) + (u / q).powi(2);
    -10.0 * denom_sq.max(1e-12).log10()
}

/// Johann Gottlob Topfer (1833) *Normalmensur* organ pipe diameter scale ratio at `semitones` above reference.
#[inline]
pub fn topfer_organ_pipe_diameter_ratio(semitones_above_ref: f64) -> f64 {
    let s = if semitones_above_ref.is_finite() {
        semitones_above_ref.clamp(-128.0, 128.0)
    } else {
        0.0
    };
    2.0_f64.powf(-s / 16.0)
}
