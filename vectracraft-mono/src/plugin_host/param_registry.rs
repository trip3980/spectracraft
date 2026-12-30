// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Static DAW automation parameter metadata, normalization helpers, and authoritative
//! 22-parameter registry (`plugin_host` leaf spoke, zero display-only fields).

use super::PluginParamId;
use serde::{Deserialize, Serialize};

/// Unit category reported to DAW automation lanes and control surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParameterUnit {
    Toggle,
    DiscreteIndex,
    Percent,
    Decibels,
    Dbfs,
}

/// Static parameter metadata exposed to VST3/CLAP/AU/AAX host wrappers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PluginParamSpec {
    pub id: PluginParamId,
    pub key: &'static str,
    pub name: &'static str,
    pub stage: u8,
    pub unit: ParameterUnit,
    pub min: f64,
    pub max: f64,
    pub default_plain: f64,
    pub step_count: u32,
    pub automatable_realtime: bool,
}

impl PluginParamSpec {
    pub fn normalize(&self, plain: f64) -> f64 {
        if !self.min.is_finite() || !self.max.is_finite() || self.max <= self.min {
            return 0.0;
        }
        let span = self.max - self.min;
        if !plain.is_finite() || !span.is_finite() || span <= 0.0 {
            return 0.0;
        }
        ((plain.clamp(self.min, self.max) - self.min) / span).clamp(0.0, 1.0)
    }

    pub fn denormalize(&self, normalized: f64) -> f64 {
        if !self.min.is_finite() || !self.max.is_finite() || self.max < self.min {
            return if self.default_plain.is_finite() {
                self.default_plain
            } else if self.min.is_finite() {
                self.min
            } else {
                0.0
            };
        }
        let span = self.max - self.min;
        if !span.is_finite() || span <= 0.0 {
            return self.min;
        }
        let n = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            self.normalize(self.default_plain)
        };
        let raw = self.min + n * span;
        if self.step_count > 0 {
            let steps = f64::from(self.step_count);
            (self.min + ((n * steps).round() / steps) * span).clamp(self.min, self.max)
        } else {
            raw.clamp(self.min, self.max)
        }
    }
}

/// Authoritative DAW automation parameter registry (zero display-only fields).
pub const PLUGIN_PARAMS: [PluginParamSpec; 22] = [
    PluginParamSpec {
        id: PluginParamId::SourceIndex,
        key: "stage1.source_index",
        name: "Stage 1 Source Profile",
        stage: 1,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 137.0,
        default_plain: 0.0,
        step_count: 137,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::CharacterTarget,
        key: "stage1.character_target",
        name: "Stage 1 Character",
        stage: 1,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 3.0,
        default_plain: 0.0,
        step_count: 3,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::SignalPath,
        key: "stage1.signal_path",
        name: "Stage 1 Signal Path",
        stage: 1,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 4.0,
        default_plain: 0.0,
        step_count: 4,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::SourceVariant,
        key: "stage1.source_variant",
        name: "Stage 1 Source Variant",
        stage: 1,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 4.0,
        default_plain: 0.0,
        step_count: 4,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::StraightenMode,
        key: "stage1.straighten_mode",
        name: "Stage 1 Light Straighten",
        stage: 1,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 2.0,
        default_plain: 0.0,
        step_count: 2,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::PreserveBends,
        key: "stage1.preserve_bends",
        name: "Stage 1 Preserve Bends",
        stage: 1,
        unit: ParameterUnit::Toggle,
        min: 0.0,
        max: 1.0,
        default_plain: 1.0,
        step_count: 1,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::ProfileGuidance,
        key: "stage1.profile_guidance",
        name: "Stage 1 Profile Guidance",
        stage: 1,
        unit: ParameterUnit::Percent,
        min: 0.0,
        max: 1.0,
        default_plain: 0.75,
        step_count: 0,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::MicEnabled,
        key: "stage3.mic_enabled",
        name: "Stage 3 Microphone Active",
        stage: 3,
        unit: ParameterUnit::Toggle,
        min: 0.0,
        max: 1.0,
        default_plain: 0.0,
        step_count: 1,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::MicCatalogIndex,
        key: "stage3.mic_index",
        name: "Stage 3 Microphone Model",
        stage: 3,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 971.0,
        default_plain: 0.0,
        step_count: 971,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::PreampDrive,
        key: "stage3.preamp_drive",
        name: "Stage 3 Preamp Drive",
        stage: 3,
        unit: ParameterUnit::Percent,
        min: 0.0,
        max: 1.0,
        default_plain: 0.0,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::RoomEnabled,
        key: "stage4.room_enabled",
        name: "Stage 4 Space / Room Active",
        stage: 4,
        unit: ParameterUnit::Toggle,
        min: 0.0,
        max: 1.0,
        default_plain: 0.0,
        step_count: 1,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::RoomPreset,
        key: "stage4.room_preset",
        name: "Stage 4 Room Preset",
        stage: 4,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 4.0,
        default_plain: 1.0,
        step_count: 4,
        automatable_realtime: false,
    },
    PluginParamSpec {
        id: PluginParamId::PluginSlotEnabled,
        key: "stage5.plugin_enabled",
        name: "Stage 5 Plugin Slot Active",
        stage: 5,
        unit: ParameterUnit::Toggle,
        min: 0.0,
        max: 1.0,
        default_plain: 0.0,
        step_count: 1,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::PluginSlotModel,
        key: "stage5.plugin_model",
        name: "Stage 5 Plugin Processor",
        stage: 5,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 4.0,
        default_plain: 0.0,
        step_count: 4,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::PluginEqLowDb,
        key: "stage5.eq_low_db",
        name: "Stage 5 Gentle EQ Low",
        stage: 5,
        unit: ParameterUnit::Decibels,
        min: -6.0,
        max: 6.0,
        default_plain: 0.0,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::PluginEqHighDb,
        key: "stage5.eq_high_db",
        name: "Stage 5 Gentle EQ High",
        stage: 5,
        unit: ParameterUnit::Decibels,
        min: -6.0,
        max: 6.0,
        default_plain: 0.0,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::PluginAmount,
        key: "stage5.amount",
        name: "Stage 5 Intensity",
        stage: 5,
        unit: ParameterUnit::Percent,
        min: 0.0,
        max: 1.0,
        default_plain: 0.45,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::PluginCeilingDbfs,
        key: "stage5.ceiling_dbfs",
        name: "Stage 5 Limiter Ceiling",
        stage: 5,
        unit: ParameterUnit::Dbfs,
        min: -6.0,
        max: -0.1,
        default_plain: -1.0,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::VectorFullnessAndDepth,
        key: "stage1.vector_fullness_depth",
        name: "Vector Fullness & Depth",
        stage: 1,
        unit: ParameterUnit::Percent,
        min: 0.0,
        max: 1.0,
        default_plain: 0.35,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::VectorPluckClarity,
        key: "stage1.vector_pluck_clarity",
        name: "Vector Pluck Clarity",
        stage: 1,
        unit: ParameterUnit::Percent,
        min: 0.0,
        max: 1.0,
        default_plain: 0.53,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::VectorFloorCleanliness,
        key: "stage1.vector_floor_cleanliness",
        name: "Vector Floor Cleanliness",
        stage: 1,
        unit: ParameterUnit::Percent,
        min: 0.0,
        max: 1.0,
        default_plain: 0.50,
        step_count: 0,
        automatable_realtime: true,
    },
    PluginParamSpec {
        id: PluginParamId::VectorSoloStem,
        key: "stage1.vector_solo_stem",
        name: "Vector Solo Layer",
        stage: 1,
        unit: ParameterUnit::DiscreteIndex,
        min: 0.0,
        max: 5.0,
        default_plain: 0.0,
        step_count: 5,
        automatable_realtime: true,
    },
];

pub fn param_spec(id: PluginParamId) -> &'static PluginParamSpec {
    &PLUGIN_PARAMS[id as usize]
}
