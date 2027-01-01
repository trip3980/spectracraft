// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Studio room presets, microphone aiming, and rig geometry spoke.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomPreset {
    Small,
    Medium,
    Large,
    Open,
    Direct,
}

impl RoomPreset {
    pub const ALL: [Self; 5] = [
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::Open,
        Self::Direct,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small (10 × 10 × 10 ft)",
            Self::Medium => "Medium (20 × 20 × 10 ft)",
            Self::Large => "Large (50 × 50 × 10 ft)",
            Self::Open => "Open (Field · Ground Only)",
            Self::Direct => "Direct (No Added Room)",
        }
    }
    pub fn dimensions_m(self) -> [f32; 3] {
        match self {
            Self::Small => [
                10. * FEET_TO_METRES,
                10. * FEET_TO_METRES,
                10. * FEET_TO_METRES,
            ],
            Self::Medium => [
                20. * FEET_TO_METRES,
                20. * FEET_TO_METRES,
                10. * FEET_TO_METRES,
            ],
            Self::Large => [
                50. * FEET_TO_METRES,
                50. * FEET_TO_METRES,
                10. * FEET_TO_METRES,
            ],
            Self::Open => [
                50. * FEET_TO_METRES,
                50. * FEET_TO_METRES,
                50. * FEET_TO_METRES,
            ],
            Self::Direct => [
                10. * FEET_TO_METRES,
                10. * FEET_TO_METRES,
                10. * FEET_TO_METRES,
            ],
        }
    }
    /// Default 6-face surface indices `[-X, +X, -Y, +Y, Floor/Ground, Ceiling]`.
    pub fn default_surface_faces(self) -> [usize; 6] {
        match self {
            // SM7B reference baseline: 2-inch wedge foam (index 1) across all 6 faces
            Self::Small => [1, 1, 1, 1, 1, 1],
            // Medium studio: pine paneling walls (14), oak floor (15), acoustic tile ceiling (6)
            Self::Medium => [14, 14, 14, 14, 15, 6],
            // Large live room: lime plaster walls & ceiling (18), oak floor (15)
            Self::Large => [18, 18, 18, 18, 15, 18],
            // Open field: open boundaries (0) + grass over soil ground (29)
            Self::Open => [0, 0, 0, 0, 29, 0],
            // Direct: no reflections
            Self::Direct => [0; 6],
        }
    }
}

pub const FACE_LABELS: [&str; 6] = [
    "-X Left wall",
    "+X Right wall",
    "-Y Front wall",
    "+Y Back wall",
    "Floor / Ground",
    "Ceiling",
];

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GridDirection {
    PosX,
    NegX,
    PosY,
    NegY,
    PosZ,
    NegZ,
}

#[cfg(test)]
impl GridDirection {
    pub(crate) const ALL: [Self; 6] = [
        Self::PosX,
        Self::NegX,
        Self::PosY,
        Self::NegY,
        Self::PosZ,
        Self::NegZ,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MicAim {
    /// Pitch / tilt in degrees (-90 = straight down -Z, 0 = level, +90 = straight up +Z).
    pub tilt_x_deg: f32,
    /// Roll around microphone longitudinal axis in degrees (-180..=180).
    pub roll_y_deg: f32,
    /// Heading / azimuth in degrees in Top plan (0° = -Y toward source when mic is in front at +Y,
    /// +90° = +X right, -90° = -X left, ±180° = +Y away from source).
    pub heading_z_deg: f32,
    /// When true, the mic persistently rotates to point at the source whenever moved.
    pub follow_source: bool,
}

impl Default for MicAim {
    fn default() -> Self {
        Self {
            tilt_x_deg: 0.0,
            roll_y_deg: 0.0,
            heading_z_deg: 0.0,
            follow_source: true,
        }
    }
}

impl MicAim {
    /// Unit direction vector in world metres `[x, y, z]` where the microphone capsule points.
    pub fn direction(&self) -> [f32; 3] {
        let safe_tilt = if self.tilt_x_deg.is_finite() {
            self.tilt_x_deg.clamp(-90., 90.)
        } else {
            0.0
        };
        let safe_heading = if self.heading_z_deg.is_finite() {
            self.heading_z_deg.rem_euclid(360.0)
        } else {
            0.0
        };
        let tilt = safe_tilt.to_radians();
        let heading = safe_heading.to_radians();
        let horiz = tilt.cos();
        let x = horiz * heading.sin();
        let y = -horiz * heading.cos();
        let z = tilt.sin();
        let len = (x * x + y * y + z * z).sqrt().max(1e-6);
        [x / len, y / len, z / len]
    }
    /// Set aim angles to point from `mic_offset` (relative to source at origin) toward source `[0,0,0]`.
    /// Never modifies the microphone position.
    pub fn point_at_source(&mut self, mic_offset: [f32; 3]) {
        if !mic_offset.iter().all(|v| v.is_finite()) {
            return;
        }
        let to_src = [-mic_offset[0], -mic_offset[1], -mic_offset[2]];
        let horiz = (to_src[0] * to_src[0] + to_src[1] * to_src[1]).sqrt();
        let len = (horiz * horiz + to_src[2] * to_src[2]).sqrt();
        if len < 1e-6 {
            return;
        }
        self.tilt_x_deg = to_src[2].atan2(horiz).to_degrees().clamp(-89., 89.);
        if horiz > 1e-6 {
            self.heading_z_deg = to_src[0].atan2(-to_src[1]).to_degrees();
        }
    }
    /// Apply one of the six axis-aligned grid directions (disables follow_source, keeps position).
    #[cfg(test)]
    pub(crate) fn set_grid_direction(&mut self, dir: GridDirection) {
        self.follow_source = false;
        match dir {
            GridDirection::PosX => {
                self.tilt_x_deg = 0.;
                self.heading_z_deg = 90.;
            }
            GridDirection::NegX => {
                self.tilt_x_deg = 0.;
                self.heading_z_deg = -90.;
            }
            GridDirection::PosY => {
                self.tilt_x_deg = 0.;
                self.heading_z_deg = 180.;
            }
            GridDirection::NegY => {
                self.tilt_x_deg = 0.;
                self.heading_z_deg = 0.;
            }
            GridDirection::PosZ => {
                self.tilt_x_deg = 90.;
            }
            GridDirection::NegZ => {
                self.tilt_x_deg = -90.;
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn snap_angles(&mut self, step_deg: f32) {
        if step_deg.is_finite() && step_deg > 0. {
            let t = if self.tilt_x_deg.is_finite() {
                self.tilt_x_deg
            } else {
                0.0
            };
            let r = if self.roll_y_deg.is_finite() {
                self.roll_y_deg
            } else {
                0.0
            };
            let h = if self.heading_z_deg.is_finite() {
                self.heading_z_deg
            } else {
                0.0
            };
            self.tilt_x_deg = ((t / step_deg).round() * step_deg).clamp(-90., 90.);
            self.roll_y_deg = ((r / step_deg).round() * step_deg).clamp(-180., 180.);
            self.heading_z_deg = ((h / step_deg).round() * step_deg).clamp(-180., 180.);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MicSlot {
    pub label: String,
    pub catalog_index: usize,
    /// Independent pickup pattern override; when `None`, uses catalog entry's default pattern.
    pub pattern_override: Option<Pattern>,
    /// Offset from room source origin in metres: `[left/right X, forward/back Y, up/down Z]`.
    pub offset_m: [f32; 3],
    pub aim: MicAim,
    pub enabled: bool,
}

impl MicSlot {
    /// Default SM7B repeatable baseline: 2 ft (0.6096 m) directly in front (+Y) of source.
    pub fn sm7_baseline() -> Self {
        Self {
            label: "Mic 1 (SM7B Baseline)".into(),
            catalog_index: 0,
            pattern_override: None,
            offset_m: [0.0, 2.0 * FEET_TO_METRES, 0.0],
            aim: MicAim::default(),
            enabled: true,
        }
    }
    /// Effective pickup pattern actually used by the renderer (independent override or catalog default).
    pub fn effective_pattern(&self, mics: &[MicEntry]) -> Pattern {
        self.pattern_override.unwrap_or_else(|| {
            mics.get(self.catalog_index)
                .map_or(Pattern::Cardioid, |m| m.pattern)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StudioRig {
    pub source_index: usize,
    /// Optional user offset from the baseline centered-at-5-ft source origin in metres.
    /// Zero by default so the source stays centered and exactly 5 ft high as the room changes.
    pub source_offset_m: [f32; 3],
    /// Optional source lock (default false): lock source X/Y to footprint center.
    pub source_lock_center_xy: bool,
    /// Optional source lock (default false): lock source height Z to 5 ft (1.524 m).
    pub source_lock_height_5ft: bool,
    pub room_preset: RoomPreset,
    /// Physical room dimensions `[width X, depth Y, height Z]` in metres.
    pub dimensions_m: [f32; 3],
    /// Chain-link flags for `[Width, Depth, Height]`. Changing a linked axis scales other linked axes.
    pub dim_linked: [bool; 3],
    /// 6-face surface catalog indices `[-X, +X, -Y, +Y, Floor/Ground, Ceiling]`.
    pub surface_faces: [usize; 6],
    /// Room air temperature in degrees Celsius (default 20.0 °C -> 343.42 m/s).
    pub temperature_c: f32,
    pub mics: Vec<MicSlot>,
    pub selected_mic: usize,
    pub unit: Unit,
    /// Visual-only toggle for large polar pattern overlays on plans; NEVER changes audio.
    pub show_patterns: bool,
}

impl Default for StudioRig {
    fn default() -> Self {
        Self {
            source_index: 0,
            source_offset_m: [0.0, 0.0, 0.0],
            source_lock_center_xy: false,
            source_lock_height_5ft: false,
            room_preset: RoomPreset::Small,
            dimensions_m: RoomPreset::Small.dimensions_m(),
            dim_linked: [true, true, false],
            surface_faces: RoomPreset::Small.default_surface_faces(),
            temperature_c: 20.0,
            mics: vec![MicSlot::sm7_baseline()],
            selected_mic: 0,
            unit: Unit::Feet,
            show_patterns: false,
        }
    }
}

impl StudioRig {
    /// Repeatable SM7B + 2-inch wedge foam 10×10×10 ft baseline.
    pub fn sm7b_foam_reference() -> Self {
        Self::default()
    }
    /// Defined baseline source position: horizontally centered, 5 ft (1.524 m) above floor
    /// plus any explicit user adjustment `source_offset_m` (clamped safely inside room bounds).
    pub fn source_pos_m(&self) -> [f32; 3] {
        let [w, d, h] = self.dimensions_m.map(|v| {
            if v.is_finite() {
                v.clamp(1.5, 40.0)
            } else {
                3.048
            }
        });
        let base_z = (5.0 * FEET_TO_METRES).min((h - 0.25).max(0.25));
        let ox = if self.source_lock_center_xy {
            0.0
        } else {
            self.source_offset_m[0]
        };
        let oy = if self.source_lock_center_xy {
            0.0
        } else {
            self.source_offset_m[1]
        };
        let oz = if self.source_lock_height_5ft {
            0.0
        } else {
            self.source_offset_m[2]
        };
        let x = (w * 0.5 + if ox.is_finite() { ox } else { 0.0 }).clamp(0.15, (w - 0.15).max(0.15));
        let y = (d * 0.5 + if oy.is_finite() { oy } else { 0.0 }).clamp(0.15, (d - 0.15).max(0.15));
        let z = (base_z + if oz.is_finite() { oz } else { 0.0 }).clamp(0.15, (h - 0.15).max(0.15));
        [x, y, z]
    }
    /// Move the source to an absolute room position `[x, y, z]` in metres WITHOUT moving any
    /// microphones in world coordinates; re-aims mics that have `follow_source` enabled.
    pub fn set_source_pos_m(&mut self, target_m: [f32; 3]) {
        let old_src = self.source_pos_m();
        let [w, d, h] = self.dimensions_m.map(|v| {
            if v.is_finite() {
                v.clamp(1.5, 40.0)
            } else {
                3.048
            }
        });
        let base_z = (5.0 * FEET_TO_METRES).min((h - 0.25).max(0.25));
        let safe = |v: f32, fallback: f32| if v.is_finite() { v } else { fallback };
        let next_x = if self.source_lock_center_xy {
            w * 0.5
        } else {
            safe(target_m[0], old_src[0]).clamp(0.15, (w - 0.15).max(0.15))
        };
        let next_y = if self.source_lock_center_xy {
            d * 0.5
        } else {
            safe(target_m[1], old_src[1]).clamp(0.15, (d - 0.15).max(0.15))
        };
        let next_z = if self.source_lock_height_5ft {
            base_z
        } else {
            safe(target_m[2], old_src[2]).clamp(0.15, (h - 0.15).max(0.15))
        };
        self.source_offset_m = [next_x - w * 0.5, next_y - d * 0.5, next_z - base_z];
        let new_src = self.source_pos_m();
        let delta = [
            new_src[0] - old_src[0],
            new_src[1] - old_src[1],
            new_src[2] - old_src[2],
        ];
        // Keep every microphone stationary in room world coordinates
        for mic in &mut self.mics {
            for (slot, &d_axis) in mic.offset_m.iter_mut().zip(delta.iter()) {
                let prev = if slot.is_finite() { *slot } else { 0.0 };
                *slot = prev - d_axis;
            }
        }
        self.clamp_all();
    }
    /// Reset source to centered footprint + 5 ft height without changing mic model, world position, or materials.
    #[cfg(test)]
    pub(crate) fn reset_source_center_5ft(&mut self) {
        let [w, d, h] = self.dimensions_m.map(|v| {
            if v.is_finite() {
                v.clamp(1.5, 40.0)
            } else {
                3.048
            }
        });
        let base_z = (5.0 * FEET_TO_METRES).min((h - 0.25).max(0.25));
        let lock_xy = self.source_lock_center_xy;
        let lock_z = self.source_lock_height_5ft;
        self.source_lock_center_xy = false;
        self.source_lock_height_5ft = false;
        self.set_source_pos_m([w * 0.5, d * 0.5, base_z]);
        self.source_lock_center_xy = lock_xy;
        self.source_lock_height_5ft = lock_z;
    }
    /// World coordinates `[x, y, z]` in metres of microphone slot `idx`.
    pub fn mic_world_pos_m(&self, idx: usize) -> [f32; 3] {
        let src = self.source_pos_m();
        let off = self
            .mics
            .get(idx)
            .map_or([0.0, 2.0 * FEET_TO_METRES, 0.0], |m| {
                m.offset_m.map(|v| if v.is_finite() { v } else { 0.0 })
            });
        [src[0] + off[0], src[1] + off[1], src[2] + off[2]]
    }
    pub fn apply_preset(&mut self, preset: RoomPreset) {
        self.room_preset = preset;
        self.dimensions_m = preset.dimensions_m();
        self.surface_faces = preset.default_surface_faces();
        self.clamp_all();
    }
    /// Edit one physical dimension in metres, propagating proportionally to any other linked axes.
    #[cfg(test)]
    pub(crate) fn set_dimension_m(&mut self, axis: usize, new_val_m: f32) {
        if axis >= 3 || !new_val_m.is_finite() {
            return;
        }
        let clamped = new_val_m.clamp(1.5, 40.0);
        let old = if self.dimensions_m[axis].is_finite() {
            self.dimensions_m[axis].clamp(0.1, 40.0)
        } else {
            clamped
        };
        let ratio = clamped / old;
        self.dimensions_m[axis] = clamped;
        if self.dim_linked[axis] {
            for other in 0..3 {
                if other != axis && self.dim_linked[other] {
                    let prev_other = if self.dimensions_m[other].is_finite() {
                        self.dimensions_m[other]
                    } else {
                        3.048
                    };
                    self.dimensions_m[other] = (prev_other * ratio).clamp(1.5, 40.0);
                }
            }
        }
        self.clamp_all();
    }
    /// Maximum supported simultaneous microphone slots per rig.
    pub const MAX_MIC_SLOTS: usize = 4;

    /// Validate a `StudioRig` at session, engine-state, CLI, or IPC boundaries.
    /// Rejects empty or oversized microphone lists, invalid indices, non-finite parameters,
    /// and out-of-bounds geometry without mutating or silently substituting defaults.
    pub fn validate(
        &self,
        sources_len: usize,
        mics_len: usize,
        surfaces_len: usize,
    ) -> crate::Result<()> {
        if self.mics.is_empty() {
            return Err("StudioRig must contain at least one microphone slot".into());
        }
        if self.mics.len() > Self::MAX_MIC_SLOTS {
            return Err(format!(
                "StudioRig supports at most {} microphone slots (got {})",
                Self::MAX_MIC_SLOTS,
                self.mics.len()
            )
            .into());
        }
        if self.selected_mic >= self.mics.len() {
            return Err(format!(
                "selected_mic index {} out of bounds for {} microphone slot(s)",
                self.selected_mic,
                self.mics.len()
            )
            .into());
        }
        if sources_len > 0 && self.source_index >= sources_len {
            return Err(format!(
                "source_index {} out of bounds (catalog size {})",
                self.source_index, sources_len
            )
            .into());
        }
        if !self.temperature_c.is_finite() || !(-20.0..=50.0).contains(&self.temperature_c) {
            return Err("temperature_c must be finite and within [-20, 50] C".into());
        }
        for (axis, &d) in self.dimensions_m.iter().enumerate() {
            if !d.is_finite() || !(1.5..=40.0).contains(&d) {
                return Err(format!(
                    "Room dimension axis {axis} ({d}) must be finite and within [1.5, 40.0] m"
                )
                .into());
            }
        }
        for (axis, &off) in self.source_offset_m.iter().enumerate() {
            if !off.is_finite() {
                return Err(format!("source_offset_m[{axis}] must be finite").into());
            }
        }
        if surfaces_len > 0 {
            for (face, &idx) in self.surface_faces.iter().enumerate() {
                if idx >= surfaces_len {
                    return Err(format!(
                        "surface_faces[{face}] index {idx} out of bounds (catalog size {surfaces_len})"
                    )
                    .into());
                }
            }
        }
        for (i, slot) in self.mics.iter().enumerate() {
            if mics_len > 0 && slot.catalog_index >= mics_len {
                return Err(format!(
                    "mics[{i}].catalog_index {} out of bounds (catalog size {mics_len})",
                    slot.catalog_index
                )
                .into());
            }
            if !slot.offset_m.iter().all(|v| v.is_finite()) {
                return Err(format!("mics[{i}].offset_m contains non-finite coordinates").into());
            }
            if !slot.aim.heading_z_deg.is_finite()
                || !(-180.0..=180.0).contains(&slot.aim.heading_z_deg)
            {
                return Err(format!(
                    "mics[{i}].aim.heading_z_deg must be finite and within [-180.0, 180.0] deg"
                )
                .into());
            }
            if !slot.aim.tilt_x_deg.is_finite() || !(-90.0..=90.0).contains(&slot.aim.tilt_x_deg) {
                return Err(format!(
                    "mics[{i}].aim.tilt_x_deg must be finite and within [-90.0, 90.0] deg"
                )
                .into());
            }
            if !slot.aim.roll_y_deg.is_finite() || !(-180.0..=180.0).contains(&slot.aim.roll_y_deg)
            {
                return Err(format!(
                    "mics[{i}].aim.roll_y_deg must be finite and within [-180.0, 180.0] deg"
                )
                .into());
            }
        }
        Ok(())
    }

    pub fn try_active_mic(&self) -> Option<&MicSlot> {
        if self.mics.is_empty() {
            return None;
        }
        let idx = self.selected_mic.min(self.mics.len() - 1);
        self.mics.get(idx)
    }

    pub fn active_mic(&self) -> &MicSlot {
        if let Some(slot) = self.try_active_mic() {
            return slot;
        }
        static FALLBACK_MIC: std::sync::OnceLock<MicSlot> = std::sync::OnceLock::new();
        FALLBACK_MIC.get_or_init(MicSlot::sm7_baseline)
    }
    pub fn active_mic_mut(&mut self) -> &mut MicSlot {
        if self.mics.is_empty() {
            self.mics.push(MicSlot::sm7_baseline());
        }
        let idx = self.selected_mic.min(self.mics.len() - 1);
        self.selected_mic = idx;
        &mut self.mics[idx]
    }
    pub fn add_mic_slot(&mut self) {
        if self.mics.len() >= Self::MAX_MIC_SLOTS {
            return;
        }
        let n = self.mics.len() + 1;
        let offset_x = if n.is_multiple_of(2) { 0.45 } else { -0.45 };
        let mut slot = MicSlot {
            label: format!("Mic {n}"),
            catalog_index: 10, // Neumann KM 184 approx
            pattern_override: None,
            offset_m: [offset_x, 3.0 * FEET_TO_METRES, 0.10],
            aim: MicAim::default(),
            enabled: true,
        };
        slot.aim.point_at_source(slot.offset_m);
        self.mics.push(slot);
        self.selected_mic = self.mics.len() - 1;
        self.clamp_all();
    }
    /// Swap a microphone slot's catalog model WITHOUT moving slot position or resetting aim,
    /// automatically clearing any polar pattern override unsupported by the newly selected capsule.
    pub fn swap_mic_model(&mut self, slot_idx: usize, catalog_index: usize) {
        let catalog = mic_catalog();
        let mics_len = catalog.len();
        if mics_len == 0 || slot_idx >= self.mics.len() {
            return;
        }
        let bounded = catalog_index.min(mics_len - 1);
        self.mics[slot_idx].catalog_index = bounded;
        if let (Some(ovr), Some(entry)) =
            (self.mics[slot_idx].pattern_override, catalog.get(bounded))
        {
            if !entry.supports_pattern(ovr) {
                self.mics[slot_idx].pattern_override = None;
            }
        }
    }

    /// Move the active microphone to an absolute world coordinate `[x, y, z]` in metres inside
    /// the room, clamping safely within wall margins and preserving auto-follow or manual aim.
    pub fn set_active_mic_world_pos_m(&mut self, world_target_m: [f32; 3]) {
        if self.mics.is_empty() {
            self.mics.push(MicSlot::sm7_baseline());
        }
        let src = self.source_pos_m();
        let cur_world = self.mic_world_pos_m(self.selected_mic);
        let safe_axis = |i: usize| -> f32 {
            if world_target_m[i].is_finite() {
                world_target_m[i]
            } else {
                cur_world[i]
            }
        };
        let next_off = [
            safe_axis(0) - src[0],
            safe_axis(1) - src[1],
            safe_axis(2) - src[2],
        ];
        let idx = self.selected_mic.min(self.mics.len() - 1);
        self.mics[idx].offset_m = next_off;
        self.clamp_all();
    }

    /// Select a polar pickup pattern on `slot_idx` strictly from the active microphone's
    /// physical `supported_patterns()`, returning `true` when accepted.
    pub fn set_constrained_mic_pattern(
        &mut self,
        slot_idx: usize,
        requested: Pattern,
        mics: &[MicEntry],
    ) -> bool {
        let Some(slot) = self.mics.get_mut(slot_idx) else {
            return false;
        };
        let Some(entry) = mics.get(slot.catalog_index) else {
            return false;
        };
        if !entry.supports_pattern(requested) {
            return false;
        }
        slot.pattern_override = if requested == entry.pattern {
            None
        } else {
            Some(requested)
        };
        true
    }
    pub fn clamp_all(&mut self) {
        if self.mics.is_empty() {
            self.mics.push(MicSlot::sm7_baseline());
        }
        if self.mics.len() > Self::MAX_MIC_SLOTS {
            self.mics.truncate(Self::MAX_MIC_SLOTS);
        }
        self.selected_mic = self.selected_mic.min(self.mics.len() - 1);
        if !self.temperature_c.is_finite() {
            self.temperature_c = 20.0;
        }
        self.temperature_c = self.temperature_c.clamp(-20.0, 50.0);
        for d in &mut self.dimensions_m {
            *d = if d.is_finite() {
                d.clamp(1.5, 40.0)
            } else {
                3.048
            };
        }
        for (axis, off) in self.source_offset_m.iter_mut().enumerate() {
            let max_off = self.dimensions_m[axis];
            *off = if off.is_finite() {
                off.clamp(-max_off, max_off)
            } else {
                0.0
            };
        }
        let size = self.dimensions_m;
        let src = self.source_pos_m();
        for mic in &mut self.mics {
            for i in 0..3 {
                let v = if mic.offset_m[i].is_finite() {
                    mic.offset_m[i]
                } else {
                    0.0
                };
                mic.offset_m[i] = v.clamp(0.10 - src[i], size[i] - src[i] - 0.10);
            }
            let dist =
                (mic.offset_m[0].powi(2) + mic.offset_m[1].powi(2) + mic.offset_m[2].powi(2))
                    .sqrt();
            if dist < 0.20 {
                let plus_y_room = size[1] - src[1] - 0.10;
                let minus_y_room = src[1] - 0.10;
                let fallback_y = if plus_y_room >= 0.20 {
                    0.20
                } else if minus_y_room >= 0.20 {
                    -0.20
                } else if plus_y_room >= minus_y_room {
                    plus_y_room.max(0.0)
                } else {
                    -minus_y_room.max(0.0)
                };
                mic.offset_m = [0.0, fallback_y, 0.0];
            }
            mic.aim.heading_z_deg = if mic.aim.heading_z_deg.is_finite() {
                let wrapped = (mic.aim.heading_z_deg + 180.0).rem_euclid(360.0) - 180.0;
                if wrapped == -180.0 && mic.aim.heading_z_deg > 0.0 {
                    180.0
                } else {
                    wrapped
                }
            } else {
                0.0
            };
            mic.aim.tilt_x_deg = if mic.aim.tilt_x_deg.is_finite() {
                mic.aim.tilt_x_deg.clamp(-89.0, 89.0)
            } else {
                0.0
            };
            mic.aim.roll_y_deg = if mic.aim.roll_y_deg.is_finite() {
                mic.aim.roll_y_deg.clamp(-180.0, 180.0)
            } else {
                0.0
            };
            if mic.aim.follow_source {
                mic.aim.point_at_source(mic.offset_m);
                mic.aim.tilt_x_deg = mic.aim.tilt_x_deg.clamp(-89.0, 89.0);
            }
        }
    }
    /// Acoustic key that excludes visual-only fields (`unit`, `show_patterns`, camera, layout).
    #[cfg(test)]
    pub(crate) fn acoustic_fingerprint(&self) -> AcousticFingerprint {
        let q = |v: f32| (v * 10000.0).round() as i32 as u32;
        (
            self.source_index,
            [
                q(self.source_offset_m[0]),
                q(self.source_offset_m[1]),
                q(self.source_offset_m[2]),
            ],
            self.room_preset,
            [
                q(self.dimensions_m[0]),
                q(self.dimensions_m[1]),
                q(self.dimensions_m[2]),
            ],
            self.surface_faces,
            q(self.temperature_c),
            self.selected_mic,
            self.mics
                .iter()
                .map(|m| {
                    let d = m.aim.direction();
                    (
                        m.catalog_index,
                        m.pattern_override,
                        [q(m.offset_m[0]), q(m.offset_m[1]), q(m.offset_m[2])],
                        [q(d[0]), q(d[1]), q(d[2])],
                        m.enabled,
                    )
                })
                .collect(),
        )
    }
}

/// Quantized per-slot acoustic identity (catalog model, pattern override, position, aim, enabled).
#[cfg(test)]
pub(crate) type MicSlotFingerprint = (usize, Option<Pattern>, [u32; 3], [u32; 3], bool);

/// Quantized acoustic state of a `StudioRig`, excluding all display-only/layout/camera state.
#[cfg(test)]
pub(crate) type AcousticFingerprint = (
    usize,
    [u32; 3],
    RoomPreset,
    [u32; 3],
    [usize; 6],
    u32,
    usize,
    Vec<MicSlotFingerprint>,
);

/// Six intuitive 3-D capsule orientation presets driving `MicAim` and the read-only isometric
/// orientation cube without cluttering the room stage with rotational handles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicAimPreset {
    #[default]
    FacePerformerAuto,
    StraightOnZero,
    FaceBackWall180,
    SidewaysLeft90,
    SidewaysRight90,
    AngledUp45,
    AngledDown45,
}

impl MicAimPreset {
    pub const ALL: [Self; 7] = [
        Self::FacePerformerAuto,
        Self::StraightOnZero,
        Self::FaceBackWall180,
        Self::SidewaysLeft90,
        Self::SidewaysRight90,
        Self::AngledUp45,
        Self::AngledDown45,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::FacePerformerAuto => "Face Performer (Auto)",
            Self::StraightOnZero => "Straight On (0 deg)",
            Self::FaceBackWall180 => "Face Back Wall (180 deg)",
            Self::SidewaysLeft90 => "Sideways Left (-90 deg)",
            Self::SidewaysRight90 => "Sideways Right (+90 deg)",
            Self::AngledUp45 => "Angled Up (+45 deg)",
            Self::AngledDown45 => "Angled Down (-45 deg)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::FacePerformerAuto => "Face Performer",
            Self::StraightOnZero => "Straight (0°)",
            Self::FaceBackWall180 => "Back Wall (180°)",
            Self::SidewaysLeft90 => "Left (-90°)",
            Self::SidewaysRight90 => "Right (+90°)",
            Self::AngledUp45 => "Tilt Up (+45°)",
            Self::AngledDown45 => "Tilt Down (-45°)",
        }
    }

    pub fn from_aim(aim: &MicAim) -> Self {
        if aim.follow_source {
            return Self::FacePerformerAuto;
        }
        if aim.tilt_x_deg >= 25.0 {
            return Self::AngledUp45;
        }
        if aim.tilt_x_deg <= -25.0 {
            return Self::AngledDown45;
        }
        let h = aim.heading_z_deg;
        if (-35.0..=35.0).contains(&h) {
            Self::StraightOnZero
        } else if h > 35.0 && h < 135.0 {
            Self::SidewaysRight90
        } else if h < -35.0 && h > -135.0 {
            Self::SidewaysLeft90
        } else {
            Self::FaceBackWall180
        }
    }

    pub fn apply_to_slot(self, slot: &mut MicSlot) {
        match self {
            Self::FacePerformerAuto => {
                slot.aim.follow_source = true;
                slot.aim.point_at_source(slot.offset_m);
            }
            Self::StraightOnZero => {
                slot.aim.follow_source = false;
                slot.aim.heading_z_deg = 0.0;
                slot.aim.tilt_x_deg = 0.0;
            }
            Self::FaceBackWall180 => {
                slot.aim.follow_source = false;
                slot.aim.heading_z_deg = 180.0;
                slot.aim.tilt_x_deg = 0.0;
            }
            Self::SidewaysLeft90 => {
                slot.aim.follow_source = false;
                slot.aim.heading_z_deg = -90.0;
                slot.aim.tilt_x_deg = 0.0;
            }
            Self::SidewaysRight90 => {
                slot.aim.follow_source = false;
                slot.aim.heading_z_deg = 90.0;
                slot.aim.tilt_x_deg = 0.0;
            }
            Self::AngledUp45 => {
                slot.aim.follow_source = false;
                slot.aim.point_at_source(slot.offset_m);
                slot.aim.tilt_x_deg = 45.0;
            }
            Self::AngledDown45 => {
                slot.aim.follow_source = false;
                slot.aim.point_at_source(slot.offset_m);
                slot.aim.tilt_x_deg = -45.0;
            }
        }
    }
}
