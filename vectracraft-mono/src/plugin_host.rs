// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! DAW Plugin Host Contract, Automation Parameter Table, Real-Time Stage 5 Streaming DSP,
//! and Optional C-ABI Bridge (`--features plugin-ffi`).
//!
//! Designed so external Rust plugin frameworks (`nih-plug`, `clack`, `clap-sys`) and
//! C/C++/Objective-C++ DAW SDK wrappers (VST3, AUv3, AAX, ARA2, JUCE) can host VectraCraft's
//! authoritative five-stage pipeline without pulling in GUI, windowing, dialog, or OS audio
//! device crates.
//!
//! Enforced invariants:
//! - Five-stage order preserved: Stage 1 Dry -> Stage 2 Surgical Dry -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Plugin.
//! - Zero original PCM blending: no dry/wet mix knob against the host raw reference input.
//! - Independent stage bypass: Stages 3, 4, and 5 default OFF (bit-identical pass-through).
//! - Display isolation: zero UI/layout parameters exist in the automation table or state chunks.

use crate::book_priors::{
    AcousticHdrSolidPipeline, CachedHdrVectorStems, HdrSolidGradingControls, RealtimeSliderParams,
    SoloVectorStem, CATALOG_204,
};
use crate::pipeline::{
    AudioPipelineEngine, EngineStateSnapshot, PipelineStageSummary, PluginId, PostDryPipelineConfig,
};
use crate::platform::AtomicRealtimeSliderBus;
use crate::region_edit::{apply_anchor_locked_vector_touchup, DryRegionEdit, RegionEditOutput};
use crate::reperform::{
    CharacterTarget, SignalPathStyle, SourceCharacterVariant, StraightenMode, VoicingControls,
};
use crate::studio_catalog::RoomPreset;
use crate::{Result, VectorRegionPin};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::f64::consts::TAU;
use std::sync::Arc;

mod param_registry;
mod rt_stage5;
pub use self::param_registry::{param_spec, ParameterUnit, PluginParamSpec, PLUGIN_PARAMS};
pub use self::rt_stage5::RealtimeStage5Processor;

/// Semantic version of the DAW plugin host ABI (`include/vectracraft_plugin.h`).
pub const PLUGIN_ABI_VERSION: u32 = 1;

/// Canonical plugin identity and bus capability descriptor for VST3, CLAP, AUv3, AAX, and ARA2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub abi_version: u32,
    pub id: &'static str,
    pub name: &'static str,
    pub vendor: &'static str,
    pub version: &'static str,
    pub audio_inputs: u16,
    pub audio_outputs: u16,
    pub supports_mono_in_mono_out: bool,
    pub supports_mono_in_stereo_out: bool,
    pub supports_ara2_offline_stages_1_2: bool,
    pub supports_realtime_stages_3_5: bool,
    #[serde(default)]
    pub supports_realtime_stage_5: bool,
    pub state_chunk_format: &'static str,
}

impl PluginDescriptor {
    pub const fn canonical() -> Self {
        Self {
            abi_version: PLUGIN_ABI_VERSION,
            id: "com.storytold.vectracraft",
            name: "VectraCraft",
            vendor: "StoryTold",
            version: env!("CARGO_PKG_VERSION"),
            audio_inputs: 1,
            audio_outputs: 2,
            supports_mono_in_mono_out: true,
            supports_mono_in_stereo_out: true,
            supports_ara2_offline_stages_1_2: true,
            supports_realtime_stages_3_5: false,
            supports_realtime_stage_5: true,
            state_chunk_format: "application/vnd.vectracraft.engine-state+json;version=1",
        }
    }
}

/// Stable DAW automation parameter identifiers (numeric IDs must never be renumbered).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginParamId {
    SourceIndex = 0,
    CharacterTarget = 1,
    SignalPath = 2,
    SourceVariant = 3,
    StraightenMode = 4,
    PreserveBends = 5,
    ProfileGuidance = 6,
    MicEnabled = 7,
    MicCatalogIndex = 8,
    PreampDrive = 9,
    RoomEnabled = 10,
    RoomPreset = 11,
    PluginSlotEnabled = 12,
    PluginSlotModel = 13,
    PluginEqLowDb = 14,
    PluginEqHighDb = 15,
    PluginAmount = 16,
    PluginCeilingDbfs = 17,
    VectorFullnessAndDepth = 18,
    VectorPluckClarity = 19,
    VectorFloorCleanliness = 20,
    VectorSoloStem = 21,
}

impl PluginParamId {
    pub const ALL: [PluginParamId; 22] = [
        Self::SourceIndex,
        Self::CharacterTarget,
        Self::SignalPath,
        Self::SourceVariant,
        Self::StraightenMode,
        Self::PreserveBends,
        Self::ProfileGuidance,
        Self::MicEnabled,
        Self::MicCatalogIndex,
        Self::PreampDrive,
        Self::RoomEnabled,
        Self::RoomPreset,
        Self::PluginSlotEnabled,
        Self::PluginSlotModel,
        Self::PluginEqLowDb,
        Self::PluginEqHighDb,
        Self::PluginAmount,
        Self::PluginCeilingDbfs,
        Self::VectorFullnessAndDepth,
        Self::VectorPluckClarity,
        Self::VectorFloorCleanliness,
        Self::VectorSoloStem,
    ];

    pub const fn from_u32(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::SourceIndex),
            1 => Some(Self::CharacterTarget),
            2 => Some(Self::SignalPath),
            3 => Some(Self::SourceVariant),
            4 => Some(Self::StraightenMode),
            5 => Some(Self::PreserveBends),
            6 => Some(Self::ProfileGuidance),
            7 => Some(Self::MicEnabled),
            8 => Some(Self::MicCatalogIndex),
            9 => Some(Self::PreampDrive),
            10 => Some(Self::RoomEnabled),
            11 => Some(Self::RoomPreset),
            12 => Some(Self::PluginSlotEnabled),
            13 => Some(Self::PluginSlotModel),
            14 => Some(Self::PluginEqLowDb),
            15 => Some(Self::PluginEqHighDb),
            16 => Some(Self::PluginAmount),
            17 => Some(Self::PluginCeilingDbfs),
            18 => Some(Self::VectorFullnessAndDepth),
            19 => Some(Self::VectorPluckClarity),
            20 => Some(Self::VectorFloorCleanliness),
            21 => Some(Self::VectorSoloStem),
            _ => None,
        }
    }
}

// ======================= UNIFIED DAW PLUGIN HOST FACADE =======================

/// Complete, UI-free DAW plugin host combining [`AudioPipelineEngine`] (Stages 1–5 + ARA2 clip
/// processing + preset chunks), automated parameter mapping (`PLUGIN_PARAMS`),
/// [`AtomicRealtimeSliderBus`] zero-allocation Law-29 vector stem mixing, Law-30 anchor-locked
/// `P1..P8` surgical touch-up pins, and [`RealtimeStage5Processor`] (zero-allocation Stage 5 streaming).
pub struct DawPluginHost {
    engine: AudioPipelineEngine,
    rt_stage5: RealtimeStage5Processor,
    slider_bus: Arc<AtomicRealtimeSliderBus>,
    cached_vector_stems: Option<Arc<CachedHdrVectorStems>>,
    locked_anchor_dry: Option<Vec<f32>>,
    active_vector_dry: Option<Vec<f32>>,
    vector_pins: Vec<(VectorRegionPin, DryRegionEdit)>,
}

impl DawPluginHost {
    pub fn new(sample_rate: u32, max_block_size: usize) -> Result<Self> {
        let engine = AudioPipelineEngine::new(sample_rate)?;
        let rt_stage5 = RealtimeStage5Processor::new(sample_rate, max_block_size)?;
        let slider_bus = Arc::new(AtomicRealtimeSliderBus::default());
        Ok(Self {
            engine,
            rt_stage5,
            slider_bus,
            cached_vector_stems: None,
            locked_anchor_dry: None,
            active_vector_dry: None,
            vector_pins: Vec::new(),
        })
    }

    pub const fn descriptor() -> PluginDescriptor {
        PluginDescriptor::canonical()
    }

    pub const fn param_specs() -> &'static [PluginParamSpec] {
        &PLUGIN_PARAMS
    }

    pub fn prepare(&mut self, sample_rate: u32, max_block_size: usize) -> Result<()> {
        let prev_rate = self.engine.sample_rate();
        self.engine.prepare(sample_rate)?;
        self.rt_stage5.prepare(sample_rate, max_block_size)?;
        if prev_rate != sample_rate {
            self.cached_vector_stems = None;
            self.locked_anchor_dry = None;
            self.active_vector_dry = None;
            self.vector_pins.clear();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.rt_stage5.reset();
    }

    pub fn sample_rate(&self) -> u32 {
        self.engine.sample_rate()
    }

    pub fn max_block_size(&self) -> usize {
        self.rt_stage5.max_block_size()
    }

    /// Reported host delay compensation latency in samples.
    pub fn latency_samples(&self) -> usize {
        self.rt_stage5
            .latency_samples(&self.engine.post_dry_config().plugin_slot)
    }

    pub fn engine(&self) -> &AudioPipelineEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut AudioPipelineEngine {
        &mut self.engine
    }

    /// Shared lock-free atomic slider bus read directly during real-time vector stem mixing.
    pub fn realtime_slider_bus(&self) -> Arc<AtomicRealtimeSliderBus> {
        self.slider_bus.clone()
    }

    /// Current Law-29 real-time vector stem fader parameters loaded atomically from the bus.
    pub fn realtime_sliders(&self) -> RealtimeSliderParams {
        self.slider_bus.load()
    }

    /// Read plain value for any parameter in `PLUGIN_PARAMS`.
    pub fn get_param_plain(&self, id: PluginParamId) -> f64 {
        let v = self.engine.voicing();
        let p = self.engine.post_dry_config();
        match id {
            PluginParamId::SourceIndex => p.rig.source_index as f64,
            PluginParamId::CharacterTarget => match v.character_target {
                CharacterTarget::Keep => 0.0,
                CharacterTarget::Natural => 1.0,
                CharacterTarget::Analog => 2.0,
                CharacterTarget::Digital => 3.0,
            },
            PluginParamId::SignalPath => match v.signal_path {
                SignalPathStyle::Default => 0.0,
                SignalPathStyle::Miced => 1.0,
                SignalPathStyle::PickupDirect => 2.0,
                SignalPathStyle::AnalogPreamp => 3.0,
                SignalPathStyle::CleanDigital => 4.0,
            },
            PluginParamId::SourceVariant => match v.source_variant {
                SourceCharacterVariant::Standard => 0.0,
                SourceCharacterVariant::Rich => 1.0,
                SourceCharacterVariant::Basic => 2.0,
                SourceCharacterVariant::Warm => 3.0,
                SourceCharacterVariant::Bright => 4.0,
            },
            PluginParamId::StraightenMode => match v.straighten_mode {
                StraightenMode::Off => 0.0,
                StraightenMode::Light => 1.0,
                StraightenMode::Moderate => 2.0,
            },
            PluginParamId::PreserveBends => {
                if v.straighten_preserve_bends {
                    1.0
                } else {
                    0.0
                }
            }
            PluginParamId::ProfileGuidance => v.profile_guidance_strength,
            PluginParamId::MicEnabled => {
                if p.mic_enabled {
                    1.0
                } else {
                    0.0
                }
            }
            PluginParamId::MicCatalogIndex => p
                .rig
                .mics
                .get(p.rig.selected_mic)
                .map(|m| m.catalog_index as f64)
                .unwrap_or(0.0),
            PluginParamId::PreampDrive => p.preamp_drive,
            PluginParamId::RoomEnabled => {
                if p.room_enabled {
                    1.0
                } else {
                    0.0
                }
            }
            PluginParamId::RoomPreset => match p.rig.room_preset {
                RoomPreset::Direct => 0.0,
                RoomPreset::Small => 1.0,
                RoomPreset::Medium => 2.0,
                RoomPreset::Large => 3.0,
                RoomPreset::Open => 4.0,
            },
            PluginParamId::PluginSlotEnabled => {
                if p.plugin_slot.enabled {
                    1.0
                } else {
                    0.0
                }
            }
            PluginParamId::PluginSlotModel => match p.plugin_slot.plugin_id {
                PluginId::None => 0.0,
                PluginId::GentleEq => 1.0,
                PluginId::SoftDynamics => 2.0,
                PluginId::NoiseControl => 3.0,
                PluginId::PhaseLimiter => 4.0,
            },
            PluginParamId::PluginEqLowDb => p.plugin_slot.eq_low_db,
            PluginParamId::PluginEqHighDb => p.plugin_slot.eq_high_db,
            PluginParamId::PluginAmount => p.plugin_slot.amount,
            PluginParamId::PluginCeilingDbfs => p.plugin_slot.ceiling_dbfs,
            PluginParamId::VectorFullnessAndDepth => {
                self.slider_bus.load().fullness_and_depth_0_to_1
            }
            PluginParamId::VectorPluckClarity => self.slider_bus.load().pluck_clarity_0_to_1,
            PluginParamId::VectorFloorCleanliness => {
                self.slider_bus.load().floor_cleanliness_0_to_1
            }
            PluginParamId::VectorSoloStem => {
                let s = self.slider_bus.load();
                if s.solo_removed_air || s.pro_solo_stem == SoloVectorStem::RemovedAir {
                    5.0
                } else {
                    match s.pro_solo_stem {
                        SoloVectorStem::FullMix => 0.0,
                        SoloVectorStem::PluckDetail => 1.0,
                        SoloVectorStem::DryStrings => 2.0,
                        SoloVectorStem::WoodenBody => 3.0,
                        SoloVectorStem::StageDepth => 4.0,
                        SoloVectorStem::RemovedAir => 5.0,
                    }
                }
            }
        }
    }

    /// Runtime parameter descriptor whose discrete catalog bounds (`SourceIndex`,
    /// `MicCatalogIndex`) reflect the active engine catalog size rather than static defaults.
    pub fn runtime_param_spec(&self, id: PluginParamId) -> PluginParamSpec {
        let mut spec = *param_spec(id);
        match id {
            PluginParamId::SourceIndex => {
                let max_idx = self.engine.source_count().saturating_sub(1);
                spec.max = max_idx as f64;
                spec.step_count = max_idx.min(u32::MAX as usize) as u32;
            }
            PluginParamId::MicCatalogIndex => {
                let max_idx = self.engine.mic_count().saturating_sub(1);
                spec.max = max_idx as f64;
                spec.step_count = max_idx.min(u32::MAX as usize) as u32;
            }
            _ => {}
        }
        spec
    }

    pub fn get_param_normalized(&self, id: PluginParamId) -> f64 {
        let plain = self.get_param_plain(id);
        match id {
            PluginParamId::SourceIndex => {
                let max_idx = self.engine.source_count().saturating_sub(1).max(1) as f64;
                (plain / max_idx).clamp(0.0, 1.0)
            }
            PluginParamId::MicCatalogIndex => {
                let max_idx = self.engine.mic_count().saturating_sub(1).max(1) as f64;
                (plain / max_idx).clamp(0.0, 1.0)
            }
            _ => param_spec(id).normalize(plain),
        }
    }

    /// Set a plain parameter value with finite validation and catalog clamping.
    pub fn set_param_plain(&mut self, id: PluginParamId, plain: f64) -> Result<()> {
        if !plain.is_finite() {
            return Err("Plugin parameter value must be finite".into());
        }
        let max_src = self.engine.source_count().saturating_sub(1);
        let max_mic = self.engine.mic_count().saturating_sub(1);

        match id {
            PluginParamId::SourceIndex => {
                let idx = (plain.round().max(0.0) as usize).min(max_src);
                self.engine.post_dry_config_mut().rig.source_index = idx;
            }
            PluginParamId::CharacterTarget => {
                let mut v = self.engine.voicing().clone();
                v.character_target = match plain.round() as i32 {
                    1 => CharacterTarget::Natural,
                    2 => CharacterTarget::Analog,
                    3 => CharacterTarget::Digital,
                    _ => CharacterTarget::Keep,
                };
                self.engine.set_voicing(v);
            }
            PluginParamId::SignalPath => {
                let mut v = self.engine.voicing().clone();
                v.signal_path = match plain.round() as i32 {
                    1 => SignalPathStyle::Miced,
                    2 => SignalPathStyle::PickupDirect,
                    3 => SignalPathStyle::AnalogPreamp,
                    4 => SignalPathStyle::CleanDigital,
                    _ => SignalPathStyle::Default,
                };
                self.engine.set_voicing(v);
            }
            PluginParamId::SourceVariant => {
                let mut v = self.engine.voicing().clone();
                v.source_variant = match plain.round() as i32 {
                    1 => SourceCharacterVariant::Rich,
                    2 => SourceCharacterVariant::Basic,
                    3 => SourceCharacterVariant::Warm,
                    4 => SourceCharacterVariant::Bright,
                    _ => SourceCharacterVariant::Standard,
                };
                self.engine.set_voicing(v);
            }
            PluginParamId::StraightenMode => {
                let mut v = self.engine.voicing().clone();
                v.straighten_mode = match plain.round() as i32 {
                    1 => StraightenMode::Light,
                    2 => StraightenMode::Moderate,
                    _ => StraightenMode::Off,
                };
                self.engine.set_voicing(v);
            }
            PluginParamId::PreserveBends => {
                let mut v = self.engine.voicing().clone();
                v.straighten_preserve_bends = plain >= 0.5;
                self.engine.set_voicing(v);
            }
            PluginParamId::ProfileGuidance => {
                let mut v = self.engine.voicing().clone();
                v.profile_guidance_strength = plain.clamp(0.0, 1.0);
                self.engine.set_voicing(v);
            }
            PluginParamId::MicEnabled => {
                self.engine.post_dry_config_mut().mic_enabled = plain >= 0.5;
            }
            PluginParamId::MicCatalogIndex => {
                let idx = (plain.round().max(0.0) as usize).min(max_mic);
                let cfg = self.engine.post_dry_config_mut();
                let sel = cfg.rig.selected_mic;
                if let Some(slot) = cfg.rig.mics.get_mut(sel) {
                    slot.catalog_index = idx;
                }
            }
            PluginParamId::PreampDrive => {
                self.engine.post_dry_config_mut().preamp_drive = plain.clamp(0.0, 1.0);
            }
            PluginParamId::RoomEnabled => {
                self.engine.post_dry_config_mut().room_enabled = plain >= 0.5;
            }
            PluginParamId::RoomPreset => {
                let preset = match plain.round() as i32 {
                    0 => RoomPreset::Direct,
                    2 => RoomPreset::Medium,
                    3 => RoomPreset::Large,
                    4 => RoomPreset::Open,
                    _ => RoomPreset::Small,
                };
                self.engine.post_dry_config_mut().rig.apply_preset(preset);
            }
            PluginParamId::PluginSlotEnabled => {
                self.engine.post_dry_config_mut().plugin_slot.enabled = plain >= 0.5;
            }
            PluginParamId::PluginSlotModel => {
                let model = match plain.round() as i32 {
                    1 => PluginId::GentleEq,
                    2 => PluginId::SoftDynamics,
                    3 => PluginId::NoiseControl,
                    4 => PluginId::PhaseLimiter,
                    _ => PluginId::None,
                };
                self.engine.post_dry_config_mut().plugin_slot.plugin_id = model;
            }
            PluginParamId::PluginEqLowDb => {
                self.engine.post_dry_config_mut().plugin_slot.eq_low_db = plain.clamp(-6.0, 6.0);
            }
            PluginParamId::PluginEqHighDb => {
                self.engine.post_dry_config_mut().plugin_slot.eq_high_db = plain.clamp(-6.0, 6.0);
            }
            PluginParamId::PluginAmount => {
                self.engine.post_dry_config_mut().plugin_slot.amount = plain.clamp(0.0, 1.0);
            }
            PluginParamId::PluginCeilingDbfs => {
                self.engine.post_dry_config_mut().plugin_slot.ceiling_dbfs =
                    plain.clamp(-6.0, -0.1);
            }
            PluginParamId::VectorFullnessAndDepth => {
                let mut cur = self.slider_bus.load();
                cur.fullness_and_depth_0_to_1 = plain.clamp(0.0, 1.0);
                self.slider_bus.store(cur);
            }
            PluginParamId::VectorPluckClarity => {
                let mut cur = self.slider_bus.load();
                cur.pluck_clarity_0_to_1 = plain.clamp(0.0, 1.0);
                self.slider_bus.store(cur);
            }
            PluginParamId::VectorFloorCleanliness => {
                let mut cur = self.slider_bus.load();
                cur.floor_cleanliness_0_to_1 = plain.clamp(0.0, 1.0);
                self.slider_bus.store(cur);
            }
            PluginParamId::VectorSoloStem => {
                let mut cur = self.slider_bus.load();
                let stem = match plain.round().clamp(0.0, 5.0) as u8 {
                    1 => SoloVectorStem::PluckDetail,
                    2 => SoloVectorStem::DryStrings,
                    3 => SoloVectorStem::WoodenBody,
                    4 => SoloVectorStem::StageDepth,
                    5 => SoloVectorStem::RemovedAir,
                    _ => SoloVectorStem::FullMix,
                };
                cur.pro_solo_stem = stem;
                cur.solo_removed_air = stem == SoloVectorStem::RemovedAir;
                self.slider_bus.store(cur);
            }
        }
        Ok(())
    }

    /// Set a normalized `[0.0, 1.0]` VST3/CLAP/AU automation parameter value.
    pub fn set_param_normalized(&mut self, id: PluginParamId, normalized: f64) -> Result<()> {
        if !normalized.is_finite() {
            return Err("Normalized plugin parameter value must be finite".into());
        }
        let n = normalized.clamp(0.0, 1.0);
        let plain = match id {
            PluginParamId::SourceIndex => {
                (n * self.engine.source_count().saturating_sub(1) as f64).round()
            }
            PluginParamId::MicCatalogIndex => {
                (n * self.engine.mic_count().saturating_sub(1) as f64).round()
            }
            _ => param_spec(id).denormalize(n),
        };
        self.set_param_plain(id, plain)
    }

    // ---- Stage 1 & 2 (ARA2 / Clip-Level Offline Operations & Law 29/30 Vector Stems/Pins) ----

    pub fn regenerate_dry_from_reference(&mut self, reference_mono: &[f32]) -> Result<&[f32]> {
        let dry_vec = self
            .engine
            .regenerate_dry_from_reference(reference_mono)?
            .to_vec();
        self.locked_anchor_dry = Some(dry_vec.clone());
        self.active_vector_dry = Some(dry_vec);
        self.vector_pins.clear();
        self.cached_vector_stems = None;
        self.engine
            .dry_buffer()
            .ok_or_else(|| "Dry buffer unavailable after Stage 1 regeneration".into())
    }

    pub fn resynthesize_dry_from_cues(&mut self) -> Result<&[f32]> {
        let dry_vec = self.engine.resynthesize_dry_from_cues()?.to_vec();
        self.locked_anchor_dry = Some(dry_vec.clone());
        self.active_vector_dry = Some(dry_vec);
        self.vector_pins.clear();
        self.cached_vector_stems = None;
        self.engine
            .dry_buffer()
            .ok_or_else(|| "Dry buffer unavailable after cue resynthesis".into())
    }

    pub fn apply_dry_region_edit(&mut self, edit: &DryRegionEdit) -> Result<RegionEditOutput> {
        let out = self.engine.apply_dry_region_edit(edit)?;
        self.locked_anchor_dry = Some(out.edited_dry.clone());
        self.active_vector_dry = Some(out.edited_dry.clone());
        self.vector_pins.clear();
        self.cached_vector_stems = None;
        Ok(out)
    }

    /// Seed or replace the locked Stage-1 dry anchor buffer used by Law-30 `P1..P8` touch-up pins.
    pub fn set_locked_vector_anchor_dry(&mut self, dry_mono: &[f32]) -> Result<()> {
        if dry_mono.is_empty() || dry_mono.iter().any(|v| !v.is_finite()) {
            return Err("Locked vector anchor dry buffer must be non-empty and finite".into());
        }
        self.locked_anchor_dry = Some(dry_mono.to_vec());
        self.active_vector_dry = Some(dry_mono.to_vec());
        self.vector_pins.clear();
        self.cached_vector_stems = None;
        Ok(())
    }

    /// Active dry buffer incorporating any committed Law-30 `P1..P8` touch-up pins.
    pub fn active_vector_dry(&self) -> Option<&[f32]> {
        self.active_vector_dry
            .as_deref()
            .or_else(|| self.engine.dry_buffer())
    }

    /// Committed Law-30 non-destructive touch-up pins currently active on this plugin instance.
    pub fn vector_region_pins(&self) -> Vec<VectorRegionPin> {
        self.vector_pins.iter().map(|(p, _)| p.clone()).collect()
    }

    /// Apply a Law-30 non-destructive anchor-locked `P1..P8` vector touch-up pin (`HealGlitch`,
    /// `TightenTail`, `QuietHiss`, `BalanceBody`), evaluating strictly from `locked_anchor_dry`
    /// so repeated passes never accumulate spectral blur and outside samples stay bit-identical.
    pub fn apply_vector_touchup_pin(
        &mut self,
        edit: &DryRegionEdit,
    ) -> Result<(RegionEditOutput, VectorRegionPin)> {
        if self.locked_anchor_dry.is_none() {
            if let Some(engine_dry) = self.engine.dry_buffer() {
                let seeded = engine_dry.to_vec();
                self.locked_anchor_dry = Some(seeded.clone());
                self.active_vector_dry = Some(seeded);
            }
        }
        let anchor = self.locked_anchor_dry.as_ref().ok_or(
            "No locked Stage 1 dry anchor loaded; call set_locked_vector_anchor_dry or regenerate_dry_from_reference first",
        )?;
        let current = self.active_vector_dry.as_ref().unwrap_or(anchor);
        let rate = self.engine.sample_rate();

        const MAX_VECTOR_TOUCHUP_PINS: usize = 128;
        const MAX_PIN_ID_CHARS: usize = 64;
        let sanitized_id: String = edit
            .id
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(MAX_PIN_ID_CHARS)
            .collect();

        let existing_idx = if sanitized_id.is_empty() {
            None
        } else {
            self.vector_pins
                .iter()
                .position(|(p, _)| p.pin_id == sanitized_id)
        };
        if existing_idx.is_none() && self.vector_pins.len() >= MAX_VECTOR_TOUCHUP_PINS {
            return Err(format!(
                "Vector touch-up pin capacity reached ({MAX_VECTOR_TOUCHUP_PINS} pins)"
            )
            .into());
        }
        let next_step = match existing_idx {
            Some(idx) => {
                if edit.pass_step > 1 {
                    edit.pass_step.clamp(1, 8)
                } else {
                    self.vector_pins[idx]
                        .0
                        .pass_step
                        .saturating_add(1)
                        .clamp(1, 8)
                }
            }
            None => edit.pass_step.clamp(1, 8),
        };
        let mut clean_edit = edit.clone();
        clean_edit.pass_step = next_step;
        clean_edit.id = sanitized_id;
        if clean_edit.id.is_empty() {
            let mut next_num = self
                .vector_pins
                .iter()
                .filter_map(|(p, _)| p.pin_id.strip_prefix("pin-")?.parse::<usize>().ok())
                .max()
                .unwrap_or(0)
                .saturating_add(1)
                .max(self.vector_pins.len().saturating_add(1));
            loop {
                let candidate = format!("pin-{next_num}");
                if !self.vector_pins.iter().any(|(p, _)| p.pin_id == candidate) {
                    clean_edit.id = candidate;
                    break;
                }
                next_num = next_num.saturating_add(1);
            }
        }

        let out = apply_anchor_locked_vector_touchup(anchor, current, rate, &clean_edit)?;
        let start_s = clean_edit.start_s.min(clean_edit.end_s).max(0.0);
        let end_s = clean_edit
            .end_s
            .max(clean_edit.start_s)
            .max(start_s + 0.002);
        let strength = if clean_edit.strength.is_finite() {
            clean_edit.strength.clamp(0.0, 1.0)
        } else {
            0.55
        };
        let pin = VectorRegionPin {
            pin_id: clean_edit.id.clone(),
            start_s,
            end_s,
            min_hz: clean_edit.min_hz,
            max_hz: clean_edit.max_hz,
            action: out.effective_action,
            pass_step: next_step,
            strength,
        };
        self.active_vector_dry = Some(out.edited_dry.clone());
        match existing_idx {
            Some(idx) => self.vector_pins[idx] = (pin.clone(), clean_edit),
            None => self.vector_pins.push((pin.clone(), clean_edit)),
        }
        self.cached_vector_stems = None;
        Ok((out, pin))
    }

    /// Remove `pin_id` and deterministically reconstruct the dry buffer from `locked_anchor_dry`
    /// plus any remaining pins (`100%` bit-identical to `locked_anchor_dry` when all pins are removed).
    pub fn remove_vector_touchup_pin(&mut self, pin_id: &str) -> Result<Vec<f32>> {
        let idx = self
            .vector_pins
            .iter()
            .position(|(p, _)| p.pin_id == pin_id)
            .ok_or_else(|| format!("Vector touch-up pin '{pin_id}' not found"))?;
        let anchor = self
            .locked_anchor_dry
            .as_ref()
            .ok_or("Locked Stage 1 vector anchor missing")?;
        self.vector_pins.remove(idx);
        let rate = self.engine.sample_rate();
        let mut rebuilt = anchor.clone();
        for (_, rem_edit) in &self.vector_pins {
            let out = apply_anchor_locked_vector_touchup(anchor, &rebuilt, rate, rem_edit)?;
            rebuilt = out.edited_dry;
        }
        self.active_vector_dry = Some(rebuilt.clone());
        self.cached_vector_stems = None;
        Ok(rebuilt)
    }

    /// Pre-split `dry_mono` into cached Law-29 physical vector stems (`CachedHdrVectorStems`) using
    /// `CATALOG_204[prior_index]` so real-time audio blocks mix live automation in `< 1%` CPU with zero allocation.
    pub fn prepare_vector_stems_from_dry(
        &mut self,
        dry_mono: &[f32],
        prior_index: usize,
    ) -> Result<()> {
        if dry_mono.is_empty() || dry_mono.iter().any(|v| !v.is_finite()) {
            return Err("Vector stem input dry buffer must be non-empty and finite".into());
        }
        if self.locked_anchor_dry.is_none() {
            self.locked_anchor_dry = Some(dry_mono.to_vec());
            self.active_vector_dry = Some(dry_mono.to_vec());
        }
        let prior = &CATALOG_204[prior_index.min(CATALOG_204.len() - 1)];
        let controls = HdrSolidGradingControls {
            max_waves_per_slice: 32,
            ..Default::default()
        };
        let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            dry_mono,
            self.engine.sample_rate(),
            prior,
            &[],
            &controls,
        );
        self.cached_vector_stems = Some(Arc::new(stems));
        Ok(())
    }

    /// Zero-allocation audio-callback Law-29 vector stem block mixer reading live faders from
    /// [`AtomicRealtimeSliderBus`] (`VectorFullnessAndDepth`, `VectorPluckClarity`,
    /// `VectorFloorCleanliness`, `VectorSoloStem`).
    pub fn mix_realtime_vector_stems_block(
        &self,
        start_frame: usize,
        out_mono: &mut [f32],
    ) -> Result<()> {
        let stems = self.cached_vector_stems.as_ref().ok_or(
            "Cached vector stems are not prepared; call prepare_vector_stems_from_dry first",
        )?;
        let sliders = self.slider_bus.load();
        AcousticHdrSolidPipeline::mix_realtime_slice_into(stems, &sliders, start_frame, out_mono);
        for sample in out_mono.iter_mut() {
            if !sample.is_finite() || f64::from(*sample).abs() < 1.0e-15 {
                *sample = 0.0;
            }
        }
        Ok(())
    }

    // ---- Stages 3–5 (Fixed-Block Post-Dry Mono & Stereo) ----

    pub fn process_post_dry_mono(
        &self,
        dry_in: &[f32],
        out_buf: &mut [f32],
    ) -> Result<PipelineStageSummary> {
        self.engine.process_post_dry_buffer(dry_in, out_buf)
    }

    pub fn process_post_dry_stereo(
        &self,
        dry_in: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<PipelineStageSummary> {
        self.engine
            .process_post_dry_stereo_buffer(dry_in, out_left, out_right)
    }

    // ---- Real-Time Zero-Alloc Stage 5 Audio Callback ----

    pub fn process_realtime_stage5_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<()> {
        let slot = self.engine.post_dry_config().plugin_slot.clone();
        self.rt_stage5.process_block_mono(input, output, &slot)
    }

    pub fn process_realtime_stage5_mono_in_place(&mut self, buf: &mut [f32]) -> Result<()> {
        let slot = self.engine.post_dry_config().plugin_slot.clone();
        self.rt_stage5.process_block_mono_in_place(buf, &slot)
    }

    pub fn process_realtime_stage5_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<()> {
        let slot = self.engine.post_dry_config().plugin_slot.clone();
        self.rt_stage5
            .process_block_stereo(in_left, in_right, out_left, out_right, &slot)
    }

    pub fn process_realtime_stage5_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<()> {
        let slot = self.engine.post_dry_config().plugin_slot.clone();
        self.rt_stage5
            .process_block_stereo_in_place(left, right, &slot)
    }

    // ---- Preset State Serialization (Zero UI State) ----

    pub fn snapshot_state(&self) -> EngineStateSnapshot {
        self.engine.snapshot_state()
    }

    pub fn apply_state(&mut self, state: EngineStateSnapshot) -> Result<()> {
        self.engine.apply_state(state)?;
        self.rt_stage5.reset();
        Ok(())
    }

    pub fn export_state_json(&self) -> Result<Vec<u8>> {
        self.engine.export_state_json()
    }

    pub fn import_state_json(&mut self, bytes: &[u8]) -> Result<()> {
        self.engine.import_state_json(bytes)?;
        self.rt_stage5.reset();
        Ok(())
    }

    pub fn set_voicing(&mut self, voicing: VoicingControls) {
        self.engine.set_voicing(voicing);
    }

    pub fn set_post_dry_config(&mut self, cfg: PostDryPipelineConfig) {
        self.engine.set_post_dry_config(cfg);
        self.rt_stage5.reset();
    }
}

#[cfg(feature = "plugin-ffi")]
pub mod ffi;

#[cfg(test)]
mod tests;
