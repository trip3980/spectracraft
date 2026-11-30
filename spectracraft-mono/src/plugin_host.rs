//! DAW Plugin Host Contract, Automation Parameter Table, Real-Time Stage 5 Streaming DSP,
//! and Optional C-ABI Bridge (`--features plugin-ffi`).
//!
//! Designed so external Rust plugin frameworks (`nih-plug`, `clack`, `clap-sys`) and
//! C/C++/Objective-C++ DAW SDK wrappers (VST3, AUv3, AAX, ARA2, JUCE) can host SpectraCraft's
//! authoritative five-stage pipeline without pulling in GUI, windowing, dialog, or OS audio
//! device crates.
//!
//! Enforced invariants:
//! - Five-stage order preserved: Stage 1 Dry -> Stage 2 Surgical Dry -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Plugin.
//! - Zero original PCM blending: no dry/wet mix knob against the host raw reference input.
//! - Independent stage bypass: Stages 3, 4, and 5 default OFF (bit-identical pass-through).
//! - Display isolation: zero UI/layout parameters exist in the automation table or state chunks.

use crate::acoustics_physics::sinc8_weights_phase;
use crate::pipeline::{
    AudioPipelineEngine, EngineStateSnapshot, PipelineStageSummary, PluginId, PluginSlotConfig,
    PostDryPipelineConfig,
};
use crate::region_edit::{DryRegionEdit, RegionEditOutput};
use crate::reperform::{
    CharacterTarget, SignalPathStyle, SourceCharacterVariant, StraightenMode, VoicingControls,
};
use crate::studio_catalog::RoomPreset;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Semantic version of the DAW plugin host ABI (`include/spectracraft_plugin.h`).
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
            id: "com.storytold.spectracraft",
            name: "SpectraCraft",
            vendor: "StoryTold",
            version: env!("CARGO_PKG_VERSION"),
            audio_inputs: 1,
            audio_outputs: 2,
            supports_mono_in_mono_out: true,
            supports_mono_in_stereo_out: true,
            supports_ara2_offline_stages_1_2: true,
            supports_realtime_stages_3_5: false,
            supports_realtime_stage_5: true,
            state_chunk_format: "application/vnd.spectracraft.engine-state+json;version=1",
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
}

impl PluginParamId {
    pub const ALL: [PluginParamId; 18] = [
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
            _ => None,
        }
    }
}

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
        let span = self.max - self.min;
        if !plain.is_finite() || span <= 0.0 {
            return 0.0;
        }
        ((plain.clamp(self.min, self.max) - self.min) / span).clamp(0.0, 1.0)
    }

    pub fn denormalize(&self, normalized: f64) -> f64 {
        let n = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            self.normalize(self.default_plain)
        };
        let raw = self.min + n * (self.max - self.min);
        if self.step_count > 0 {
            let steps = f64::from(self.step_count);
            (self.min + ((n * steps).round() / steps) * (self.max - self.min))
                .clamp(self.min, self.max)
        } else {
            raw.clamp(self.min, self.max)
        }
    }
}

/// Authoritative DAW automation parameter registry (zero display-only fields).
pub const PLUGIN_PARAMS: [PluginParamSpec; 18] = [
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
];

pub fn param_spec(id: PluginParamId) -> &'static PluginParamSpec {
    &PLUGIN_PARAMS[id as usize]
}

// ======================= REAL-TIME ZERO-ALLOC STAGE 5 PROCESSOR =======================

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    #[inline]
    fn tick(&mut self, x0: f64, b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> f64 {
        let raw_y0 = b0 * x0 + b1 * self.x1 + b2 * self.x2 - a1 * self.y1 - a2 * self.y2;
        let y0 = if raw_y0.abs() < 1e-30 { 0.0 } else { raw_y0 };
        self.x2 = self.x1;
        self.x1 = x0;
        self.y2 = self.y1;
        self.y1 = y0;
        y0
    }
}

fn shelf_coeffs(
    rate: f64,
    f0: f64,
    gain_db: f64,
    high_shelf: bool,
) -> Option<(f64, f64, f64, f64, f64)> {
    if !rate.is_finite()
        || !f0.is_finite()
        || !gain_db.is_finite()
        || gain_db.abs() < 1e-3
        || f0 <= 20.0
        || f0 >= rate * 0.45
    {
        return None;
    }
    let a = 10.0_f64.powf(gain_db / 40.0);
    let w0 = TAU * f0 / rate;
    let cos_w = w0.cos();
    let alpha = w0.sin() * 0.5 * 2.0_f64.sqrt();
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = if high_shelf {
        (
            a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w),
            a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w),
            (a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    } else {
        (
            a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w),
            a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w),
            (a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha,
        )
    };
    if !a0.is_finite() || a0.abs() < 1e-12 {
        return None;
    }
    let coeffs = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
    if !coeffs.0.is_finite()
        || !coeffs.1.is_finite()
        || !coeffs.2.is_finite()
        || !coeffs.3.is_finite()
        || !coeffs.4.is_finite()
    {
        return None;
    }
    Some(coeffs)
}

#[derive(Clone, Debug)]
struct LimiterChannelState {
    delay_ring: Vec<f64>,
    tp_ring: Vec<f64>,
    sinc_hist: [f64; 8],
    pos: usize,
    gain: f64,
}

impl LimiterChannelState {
    fn new(lookahead: usize) -> Self {
        let len = lookahead.max(16);
        Self {
            delay_ring: vec![0.0; len],
            tp_ring: vec![0.0; len],
            sinc_hist: [0.0; 8],
            pos: 0,
            gain: 1.0,
        }
    }

    fn reset(&mut self) {
        self.delay_ring.fill(0.0);
        self.tp_ring.fill(0.0);
        self.sinc_hist = [0.0; 8];
        self.pos = 0;
        self.gain = 1.0;
    }
}

/// Real-time-safe, zero-allocation streaming Stage 5 processor for DAW audio callbacks.
///
/// All ring buffers and filter states are pre-allocated in [`Self::prepare`] so
/// [`Self::process_block_mono`] and [`Self::process_block_stereo`] never allocate on the heap.
pub struct RealtimeStage5Processor {
    sample_rate: u32,
    max_block_size: usize,
    lookahead: usize,
    sinc_phases: [[f64; 8]; 3],
    eq_low: [BiquadState; 2],
    eq_high: [BiquadState; 2],
    soft_dyn_env: [f64; 2],
    noise_ctrl_env: [f64; 2],
    limiter: [LimiterChannelState; 2],
    last_active_plugin: [Option<PluginId>; 2],
}

impl RealtimeStage5Processor {
    pub fn new(sample_rate: u32, max_block_size: usize) -> Result<Self> {
        if !crate::valid_rate(sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8000..=96000)"
            )
            .into());
        }
        let lookahead = ((0.003 * f64::from(sample_rate)).round() as usize).clamp(16, 256);
        Ok(Self {
            sample_rate,
            max_block_size: max_block_size.max(16),
            lookahead,
            sinc_phases: [
                sinc8_weights_phase(0.25),
                sinc8_weights_phase(0.50),
                sinc8_weights_phase(0.75),
            ],
            eq_low: [BiquadState::default(); 2],
            eq_high: [BiquadState::default(); 2],
            soft_dyn_env: [0.0; 2],
            noise_ctrl_env: [0.0; 2],
            limiter: [
                LimiterChannelState::new(lookahead),
                LimiterChannelState::new(lookahead),
            ],
            last_active_plugin: [None; 2],
        })
    }

    pub fn prepare(&mut self, sample_rate: u32, max_block_size: usize) -> Result<()> {
        if !crate::valid_rate(sample_rate) {
            return Err(format!(
                "Unsupported sample rate {sample_rate} Hz (expected 8000..=96000)"
            )
            .into());
        }
        self.sample_rate = sample_rate;
        self.max_block_size = max_block_size.max(16);
        let lookahead = ((0.003 * f64::from(sample_rate)).round() as usize).clamp(16, 256);
        if self.lookahead != lookahead {
            self.lookahead = lookahead;
            self.limiter = [
                LimiterChannelState::new(lookahead),
                LimiterChannelState::new(lookahead),
            ];
        }
        self.reset();
        Ok(())
    }

    fn reset_channel(&mut self, ch: usize) {
        self.eq_low[ch].reset();
        self.eq_high[ch].reset();
        self.soft_dyn_env[ch] = 0.0;
        self.noise_ctrl_env[ch] = 0.0;
        self.limiter[ch].reset();
        self.last_active_plugin[ch] = None;
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.reset_channel(ch);
        }
    }

    #[inline]
    fn sync_active_plugin(&mut self, ch: usize, active: Option<PluginId>) {
        if self.last_active_plugin[ch] != active {
            self.reset_channel(ch);
            self.last_active_plugin[ch] = active;
        }
    }

    /// Reported plugin delay compensation (PDC) latency in samples for the current Stage 5 config.
    pub fn latency_samples(&self, slot: &PluginSlotConfig) -> usize {
        if slot.enabled && slot.plugin_id == PluginId::PhaseLimiter {
            self.lookahead
        } else {
            0
        }
    }

    pub fn max_block_size(&self) -> usize {
        self.max_block_size
    }

    /// Zero-allocation mono audio callback processing for Stage 5.
    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if input.len() != output.len() {
            return Err("Mono block input/output length mismatch".into());
        }
        if input.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite input sample rejected in real-time Stage 5 callback".into());
        }
        output.copy_from_slice(input);
        self.process_channel_in_place(0, output, slot);
        Ok(())
    }

    /// Zero-allocation in-place mono audio callback processing for Stage 5 (DAW in-place buffers).
    pub fn process_block_mono_in_place(
        &mut self,
        buf: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if buf.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite input sample rejected in real-time Stage 5 callback".into());
        }
        self.process_channel_in_place(0, buf, slot);
        Ok(())
    }

    /// Zero-allocation stereo audio callback processing for Stage 5 (with linked stereo limiting).
    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if in_left.len() != out_left.len()
            || in_right.len() != out_right.len()
            || in_left.len() != in_right.len()
        {
            return Err("Stereo block input/output length mismatch".into());
        }
        if in_left.iter().any(|s| !s.is_finite()) || in_right.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite stereo sample rejected in real-time Stage 5 callback".into());
        }
        out_left.copy_from_slice(in_left);
        out_right.copy_from_slice(in_right);
        self.process_stereo_in_place_internal(out_left, out_right, slot);
        Ok(())
    }

    /// Zero-allocation in-place stereo audio callback processing for Stage 5 (with linked stereo limiting).
    pub fn process_block_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        slot: &PluginSlotConfig,
    ) -> Result<()> {
        if left.len() != right.len() {
            return Err("Stereo block channel length mismatch".into());
        }
        if left.iter().any(|s| !s.is_finite()) || right.iter().any(|s| !s.is_finite()) {
            return Err("Non-finite stereo sample rejected in real-time Stage 5 callback".into());
        }
        self.process_stereo_in_place_internal(left, right, slot);
        Ok(())
    }

    fn process_stereo_in_place_internal(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        slot: &PluginSlotConfig,
    ) {
        let active = if slot.enabled && slot.plugin_id != PluginId::None {
            Some(slot.plugin_id)
        } else {
            None
        };
        if active == Some(PluginId::PhaseLimiter) {
            self.sync_active_plugin(0, active);
            self.sync_active_plugin(1, active);
            let fs = f64::from(self.sample_rate.max(1));
            let amount = if slot.amount.is_finite() {
                slot.amount.clamp(0.0, 1.0)
            } else {
                0.45
            };
            let ceiling_db = if slot.ceiling_dbfs.is_finite() {
                slot.ceiling_dbfs.clamp(-6.0, -0.1)
            } else {
                -1.0
            };
            let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
            let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
            let rel = (-1.0 / (0.060 * fs)).exp();
            let sinc_phases = self.sinc_phases;
            let [lim_l, lim_r] = &mut self.limiter;
            let ring_len = lim_l.delay_ring.len().min(lim_r.delay_ring.len()).max(1);

            for (dst_l, dst_r) in left.iter_mut().zip(right.iter_mut()) {
                let driven_l = f64::from(*dst_l) * drive;
                let driven_r = f64::from(*dst_r) * drive;

                lim_l.sinc_hist.copy_within(1..8, 0);
                lim_l.sinc_hist[7] = driven_l;
                let mut pk_l = lim_l.sinc_hist[3].abs().max(driven_l.abs());
                for w in &sinc_phases {
                    let mut y = 0.0_f64;
                    for t in 0..8 {
                        y += lim_l.sinc_hist[t] * w[t];
                    }
                    pk_l = pk_l.max(y.abs());
                }

                lim_r.sinc_hist.copy_within(1..8, 0);
                lim_r.sinc_hist[7] = driven_r;
                let mut pk_r = lim_r.sinc_hist[3].abs().max(driven_r.abs());
                for w in &sinc_phases {
                    let mut y = 0.0_f64;
                    for t in 0..8 {
                        y += lim_r.sinc_hist[t] * w[t];
                    }
                    pk_r = pk_r.max(y.abs());
                }

                let delayed_l = lim_l.delay_ring[lim_l.pos];
                lim_l.delay_ring[lim_l.pos] = driven_l;
                lim_l.tp_ring[lim_l.pos] = pk_l;
                lim_l.pos = (lim_l.pos + 1) % ring_len;

                let delayed_r = lim_r.delay_ring[lim_r.pos];
                lim_r.delay_ring[lim_r.pos] = driven_r;
                lim_r.tp_ring[lim_r.pos] = pk_r;
                lim_r.pos = (lim_r.pos + 1) % ring_len;

                let mut window_peak = 0.0_f64;
                for &v in &lim_l.tp_ring[..ring_len] {
                    if v > window_peak {
                        window_peak = v;
                    }
                }
                for &v in &lim_r.tp_ring[..ring_len] {
                    if v > window_peak {
                        window_peak = v;
                    }
                }
                let target_gain = if window_peak > ceiling {
                    ceiling / window_peak
                } else {
                    1.0
                };
                if target_gain < lim_l.gain {
                    lim_l.gain = target_gain;
                } else {
                    lim_l.gain = rel * lim_l.gain + (1.0 - rel) * target_gain;
                }
                lim_r.gain = lim_l.gain;
                *dst_l = ((delayed_l * lim_l.gain).clamp(-ceiling, ceiling)) as f32;
                *dst_r = ((delayed_r * lim_l.gain).clamp(-ceiling, ceiling)) as f32;
            }
            return;
        }
        self.process_channel_in_place(0, left, slot);
        self.process_channel_in_place(1, right, slot);
    }

    fn process_channel_in_place(&mut self, ch: usize, buf: &mut [f32], slot: &PluginSlotConfig) {
        let active = if slot.enabled && slot.plugin_id != PluginId::None {
            Some(slot.plugin_id)
        } else {
            None
        };
        self.sync_active_plugin(ch, active);
        let Some(plugin_id) = active else {
            return;
        };
        let fs = f64::from(self.sample_rate.max(1));
        let amount = if slot.amount.is_finite() {
            slot.amount.clamp(0.0, 1.0)
        } else {
            0.45
        };

        match plugin_id {
            PluginId::None => {}
            PluginId::GentleEq => {
                let low_db = if slot.eq_low_db.is_finite() {
                    slot.eq_low_db.clamp(-6.0, 6.0)
                } else {
                    0.0
                };
                let high_db = if slot.eq_high_db.is_finite() {
                    slot.eq_high_db.clamp(-6.0, 6.0)
                } else {
                    0.0
                };
                let low_c = shelf_coeffs(fs, 160.0, low_db, false);
                let high_c = shelf_coeffs(fs, 4500.0, high_db, true);
                if low_c.is_none() && high_c.is_none() {
                    return;
                }
                for dst in buf.iter_mut() {
                    let mut x = f64::from(*dst);
                    if let Some((b0, b1, b2, a1, a2)) = low_c {
                        x = self.eq_low[ch].tick(x, b0, b1, b2, a1, a2);
                    }
                    if let Some((b0, b1, b2, a1, a2)) = high_c {
                        x = self.eq_high[ch].tick(x, b0, b1, b2, a1, a2);
                    }
                    *dst = x as f32;
                }
            }
            PluginId::SoftDynamics => {
                let thresh = 10.0_f64.powf((-20.0 + (1.0 - amount) * 8.0) / 20.0);
                let ratio = 1.5 + 2.0 * amount;
                let atk = (-1.0 / (0.012 * fs)).exp();
                let rel = (-1.0 / (0.120 * fs)).exp();
                let makeup = 1.0 + 0.18 * amount;
                let env = &mut self.soft_dyn_env[ch];
                for dst in buf.iter_mut() {
                    let s = f64::from(*dst);
                    let x = s.abs();
                    *env = if x > *env {
                        atk * *env + (1.0 - atk) * x
                    } else {
                        rel * *env + (1.0 - rel) * x
                    };
                    if *env < 1e-30 {
                        *env = 0.0;
                    }
                    let g = if *env > thresh {
                        (*env / thresh).powf(1.0 / ratio - 1.0)
                    } else {
                        1.0
                    };
                    *dst = ((s * g * makeup).clamp(-0.98, 0.98)) as f32;
                }
            }
            PluginId::NoiseControl => {
                let thresh = 10.0_f64.powf((-54.0 + amount * 14.0) / 20.0);
                let floor_gain = (1.0 - 0.85 * amount).clamp(0.1, 1.0);
                let atk = (-1.0 / (0.005 * fs)).exp();
                let rel = (-1.0 / (0.080 * fs)).exp();
                let env = &mut self.noise_ctrl_env[ch];
                for dst in buf.iter_mut() {
                    let s = f64::from(*dst);
                    let x = s.abs();
                    *env = if x > *env {
                        atk * *env + (1.0 - atk) * x
                    } else {
                        rel * *env + (1.0 - rel) * x
                    };
                    if *env < 1e-30 {
                        *env = 0.0;
                    }
                    let g = if *env >= thresh {
                        1.0
                    } else {
                        let t = (*env / thresh.max(1e-9)).clamp(0.0, 1.0);
                        floor_gain + (1.0 - floor_gain) * t * t
                    };
                    *dst = (s * g) as f32;
                }
            }
            PluginId::PhaseLimiter => {
                let ceiling_db = if slot.ceiling_dbfs.is_finite() {
                    slot.ceiling_dbfs.clamp(-6.0, -0.1)
                } else {
                    -1.0
                };
                let ceiling = 10.0_f64.powf(ceiling_db / 20.0);
                let drive = 10.0_f64.powf((3.5 * amount) / 20.0);
                let rel = (-1.0 / (0.060 * fs)).exp();
                let sinc_phases = self.sinc_phases;
                let lim = &mut self.limiter[ch];
                let ring_len = lim.delay_ring.len();
                for dst in buf.iter_mut() {
                    let driven = f64::from(*dst) * drive;
                    // Shift 8-tap sinc history without heap allocation
                    lim.sinc_hist.copy_within(1..8, 0);
                    lim.sinc_hist[7] = driven;
                    let mut pk = lim.sinc_hist[3].abs().max(driven.abs());
                    for w in &sinc_phases {
                        let mut y = 0.0_f64;
                        for t in 0..8 {
                            y += lim.sinc_hist[t] * w[t];
                        }
                        pk = pk.max(y.abs());
                    }
                    let delayed_sample = lim.delay_ring[lim.pos];
                    lim.delay_ring[lim.pos] = driven;
                    lim.tp_ring[lim.pos] = pk;
                    lim.pos = (lim.pos + 1) % ring_len;

                    let mut window_peak = 0.0_f64;
                    for &v in &lim.tp_ring {
                        if v > window_peak {
                            window_peak = v;
                        }
                    }
                    let target_gain = if window_peak > ceiling {
                        ceiling / window_peak
                    } else {
                        1.0
                    };
                    if target_gain < lim.gain {
                        lim.gain = target_gain;
                    } else {
                        lim.gain = rel * lim.gain + (1.0 - rel) * target_gain;
                    }
                    *dst = ((delayed_sample * lim.gain).clamp(-ceiling, ceiling)) as f32;
                }
            }
        }
    }
}

// ======================= UNIFIED DAW PLUGIN HOST FACADE =======================

/// Complete, UI-free DAW plugin host combining [`AudioPipelineEngine`] (Stages 1–5 + ARA2 clip
/// processing + preset chunks), automated parameter mapping (`PLUGIN_PARAMS`), and
/// [`RealtimeStage5Processor`] (zero-allocation audio-thread Stage 5 streaming).
pub struct DawPluginHost {
    engine: AudioPipelineEngine,
    rt_stage5: RealtimeStage5Processor,
}

impl DawPluginHost {
    pub fn new(sample_rate: u32, max_block_size: usize) -> Result<Self> {
        let engine = AudioPipelineEngine::new(sample_rate)?;
        let rt_stage5 = RealtimeStage5Processor::new(sample_rate, max_block_size)?;
        Ok(Self { engine, rt_stage5 })
    }

    pub const fn descriptor() -> PluginDescriptor {
        PluginDescriptor::canonical()
    }

    pub const fn param_specs() -> &'static [PluginParamSpec] {
        &PLUGIN_PARAMS
    }

    pub fn prepare(&mut self, sample_rate: u32, max_block_size: usize) -> Result<()> {
        self.engine.prepare(sample_rate)?;
        self.rt_stage5.prepare(sample_rate, max_block_size)?;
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
        }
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

    // ---- Stage 1 & 2 (ARA2 / Clip-Level Offline Operations) ----

    pub fn regenerate_dry_from_reference(&mut self, reference_mono: &[f32]) -> Result<&[f32]> {
        self.engine.regenerate_dry_from_reference(reference_mono)
    }

    pub fn resynthesize_dry_from_cues(&mut self) -> Result<&[f32]> {
        self.engine.resynthesize_dry_from_cues()
    }

    pub fn apply_dry_region_edit(&mut self, edit: &DryRegionEdit) -> Result<RegionEditOutput> {
        self.engine.apply_dry_region_edit(edit)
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
    }
}

// ======================= OPTIONAL STABLE C-ABI (`plugin-ffi`) =======================

#[cfg(feature = "plugin-ffi")]
pub mod ffi {
    //! Stable C-ABI symbols for VST3/AUv3/AAX/CLAP/JUCE native C/C++ plugin bridges.
    //! Matching header: `include/spectracraft_plugin.h`.
    //!
    //! All entry points catch Rust panics (`catch_unwind`) and validate pointers/lengths so
    //! unwinding never crosses FFI boundaries.

    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    pub const SC_OK: i32 = 0;
    pub const SC_ERR_NULL: i32 = -1;
    pub const SC_ERR_INVALID_ARG: i32 = -2;
    pub const SC_ERR_PROCESSING: i32 = -3;
    pub const SC_ERR_PANIC: i32 = -99;

    #[repr(C)]
    pub struct SpectraCraftPluginHandle {
        inner: DawPluginHost,
    }

    #[no_mangle]
    pub extern "C" fn spectracraft_plugin_abi_version() -> u32 {
        PLUGIN_ABI_VERSION
    }

    #[no_mangle]
    pub extern "C" fn spectracraft_plugin_param_count() -> u32 {
        PLUGIN_PARAMS.len() as u32
    }

    #[no_mangle]
    pub extern "C" fn spectracraft_plugin_create(
        sample_rate: u32,
        max_block_size: u32,
    ) -> *mut SpectraCraftPluginHandle {
        match catch_unwind(|| {
            DawPluginHost::new(sample_rate, max_block_size as usize)
                .ok()
                .map(|inner| Box::into_raw(Box::new(SpectraCraftPluginHandle { inner })))
                .unwrap_or(std::ptr::null_mut())
        }) {
            Ok(ptr) => ptr,
            Err(_) => std::ptr::null_mut(),
        }
    }

    /// # Safety
    /// `handle` must be null or a pointer previously returned by `spectracraft_plugin_create`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_destroy(handle: *mut SpectraCraftPluginHandle) {
        if handle.is_null() {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(handle));
        }));
    }

    /// # Safety
    /// `handle` must be a valid pointer returned by `spectracraft_plugin_create`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_prepare(
        handle: *mut SpectraCraftPluginHandle,
        sample_rate: u32,
        max_block_size: u32,
    ) -> i32 {
        if handle.is_null() {
            return SC_ERR_NULL;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            let h = &mut *handle;
            match h.inner.prepare(sample_rate, max_block_size as usize) {
                Ok(()) => SC_OK,
                Err(_) => SC_ERR_INVALID_ARG,
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `handle` must be a valid pointer returned by `spectracraft_plugin_create`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_reset(
        handle: *mut SpectraCraftPluginHandle,
    ) -> i32 {
        if handle.is_null() {
            return SC_ERR_NULL;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            (&mut *handle).inner.reset();
            SC_OK
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `handle` must be a valid pointer returned by `spectracraft_plugin_create`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_latency_samples(
        handle: *const SpectraCraftPluginHandle,
    ) -> u32 {
        if handle.is_null() {
            return 0;
        }
        catch_unwind(AssertUnwindSafe(|| {
            (&*handle).inner.latency_samples() as u32
        }))
        .unwrap_or(0)
    }

    /// # Safety
    /// `handle` and `out_value` must be non-null valid pointers.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_get_param_normalized(
        handle: *const SpectraCraftPluginHandle,
        param_id: u32,
        out_value: *mut f64,
    ) -> i32 {
        if handle.is_null() || out_value.is_null() {
            return SC_ERR_NULL;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            let Some(id) = PluginParamId::from_u32(param_id) else {
                return SC_ERR_INVALID_ARG;
            };
            *out_value = (&*handle).inner.get_param_normalized(id);
            SC_OK
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `handle` must be a valid pointer returned by `spectracraft_plugin_create`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_set_param_normalized(
        handle: *mut SpectraCraftPluginHandle,
        param_id: u32,
        normalized: f64,
    ) -> i32 {
        if handle.is_null() {
            return SC_ERR_NULL;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            let Some(id) = PluginParamId::from_u32(param_id) else {
                return SC_ERR_INVALID_ARG;
            };
            match (&mut *handle).inner.set_param_normalized(id, normalized) {
                Ok(()) => SC_OK,
                Err(_) => SC_ERR_INVALID_ARG,
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    const MAX_FFI_F32_FRAMES: usize = (isize::MAX as usize) / std::mem::size_of::<f32>();

    #[inline]
    fn ranges_overlap_f32(a: *const f32, b: *const f32, frames: usize) -> bool {
        if frames == 0 {
            return false;
        }
        let Some(byte_len) = frames.checked_mul(std::mem::size_of::<f32>()) else {
            return true;
        };
        let a_start = a as usize;
        let b_start = b as usize;
        let a_end = a_start.saturating_add(byte_len);
        let b_end = b_start.saturating_add(byte_len);
        a_start < b_end && b_start < a_end
    }

    /// # Safety
    /// `handle`, `in_mono`, and `out_mono` must be valid for `frames` `f32` samples.
    /// Supports both disjoint buffers and in-place buffers (`in_mono == out_mono`);
    /// partial overlap returns `SC_ERR_INVALID_ARG`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_process_post_dry_mono(
        handle: *const SpectraCraftPluginHandle,
        in_mono: *const f32,
        out_mono: *mut f32,
        frames: usize,
    ) -> i32 {
        if handle.is_null() || (frames > 0 && (in_mono.is_null() || out_mono.is_null())) {
            return SC_ERR_NULL;
        }
        if frames == 0 {
            return SC_OK;
        }
        if frames > MAX_FFI_F32_FRAMES {
            return SC_ERR_INVALID_ARG;
        }
        let in_place = std::ptr::eq(in_mono, out_mono);
        if !in_place && ranges_overlap_f32(in_mono, out_mono as *const f32, frames) {
            return SC_ERR_INVALID_ARG;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            if in_place {
                // Copy input before forming `&mut [f32]` so `&[f32]` and `&mut [f32]` never alias.
                let input_copy = std::slice::from_raw_parts(in_mono, frames).to_vec();
                let output = std::slice::from_raw_parts_mut(out_mono, frames);
                match (&*handle).inner.process_post_dry_mono(&input_copy, output) {
                    Ok(_) => SC_OK,
                    Err(_) => SC_ERR_PROCESSING,
                }
            } else {
                let input = std::slice::from_raw_parts(in_mono, frames);
                let output = std::slice::from_raw_parts_mut(out_mono, frames);
                match (&*handle).inner.process_post_dry_mono(input, output) {
                    Ok(_) => SC_OK,
                    Err(_) => SC_ERR_PROCESSING,
                }
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `handle`, `in_mono`, and `out_mono` must be valid for `frames` `f32` samples.
    /// Supports both disjoint buffers and zero-allocation in-place buffers (`in_mono == out_mono`);
    /// partial overlap returns `SC_ERR_INVALID_ARG`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_process_realtime_stage5_mono(
        handle: *mut SpectraCraftPluginHandle,
        in_mono: *const f32,
        out_mono: *mut f32,
        frames: usize,
    ) -> i32 {
        if handle.is_null() || (frames > 0 && (in_mono.is_null() || out_mono.is_null())) {
            return SC_ERR_NULL;
        }
        if frames == 0 {
            return SC_OK;
        }
        if frames > MAX_FFI_F32_FRAMES {
            return SC_ERR_INVALID_ARG;
        }
        let in_place = std::ptr::eq(in_mono, out_mono);
        if !in_place && ranges_overlap_f32(in_mono, out_mono as *const f32, frames) {
            return SC_ERR_INVALID_ARG;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            if in_place {
                let buf = std::slice::from_raw_parts_mut(out_mono, frames);
                match (&mut *handle)
                    .inner
                    .process_realtime_stage5_mono_in_place(buf)
                {
                    Ok(()) => SC_OK,
                    Err(_) => SC_ERR_PROCESSING,
                }
            } else {
                let input = std::slice::from_raw_parts(in_mono, frames);
                let output = std::slice::from_raw_parts_mut(out_mono, frames);
                match (&mut *handle)
                    .inner
                    .process_realtime_stage5_mono(input, output)
                {
                    Ok(()) => SC_OK,
                    Err(_) => SC_ERR_PROCESSING,
                }
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `handle` and channel pointers must be valid for `frames` `f32` samples.
    /// Supports disjoint buffers or paired in-place (`in_left == out_left && in_right == out_right`
    /// with non-overlapping L/R channels); rejects partial or cross-channel overlaps.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_process_realtime_stage5_stereo(
        handle: *mut SpectraCraftPluginHandle,
        in_left: *const f32,
        in_right: *const f32,
        out_left: *mut f32,
        out_right: *mut f32,
        frames: usize,
    ) -> i32 {
        if handle.is_null()
            || (frames > 0
                && (in_left.is_null()
                    || in_right.is_null()
                    || out_left.is_null()
                    || out_right.is_null()))
        {
            return SC_ERR_NULL;
        }
        if frames == 0 {
            return SC_OK;
        }
        if frames > MAX_FFI_F32_FRAMES {
            return SC_ERR_INVALID_ARG;
        }
        if ranges_overlap_f32(out_left as *const f32, out_right as *const f32, frames) {
            return SC_ERR_INVALID_ARG;
        }
        let in_place = std::ptr::eq(in_left, out_left) && std::ptr::eq(in_right, out_right);
        if !in_place
            && (ranges_overlap_f32(in_left, out_left as *const f32, frames)
                || ranges_overlap_f32(in_left, out_right as *const f32, frames)
                || ranges_overlap_f32(in_right, out_left as *const f32, frames)
                || ranges_overlap_f32(in_right, out_right as *const f32, frames))
        {
            return SC_ERR_INVALID_ARG;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            if in_place {
                let left = std::slice::from_raw_parts_mut(out_left, frames);
                let right = std::slice::from_raw_parts_mut(out_right, frames);
                match (&mut *handle)
                    .inner
                    .process_realtime_stage5_stereo_in_place(left, right)
                {
                    Ok(()) => SC_OK,
                    Err(_) => SC_ERR_PROCESSING,
                }
            } else {
                let in_l = std::slice::from_raw_parts(in_left, frames);
                let in_r = std::slice::from_raw_parts(in_right, frames);
                let out_l = std::slice::from_raw_parts_mut(out_left, frames);
                let out_r = std::slice::from_raw_parts_mut(out_right, frames);
                match (&mut *handle)
                    .inner
                    .process_realtime_stage5_stereo(in_l, in_r, out_l, out_r)
                {
                    Ok(()) => SC_OK,
                    Err(_) => SC_ERR_PROCESSING,
                }
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `handle`, `out_ptr`, and `out_len` must be valid pointers. Caller must free `*out_ptr`
    /// with `spectracraft_plugin_free_bytes(*out_ptr, *out_len)`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_export_state_json(
        handle: *const SpectraCraftPluginHandle,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32 {
        if handle.is_null() || out_ptr.is_null() || out_len.is_null() {
            return SC_ERR_NULL;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            match (&*handle).inner.export_state_json() {
                Ok(bytes) => {
                    if bytes.is_empty() {
                        *out_ptr = std::ptr::null_mut();
                        *out_len = 0;
                        return SC_OK;
                    }
                    // Convert via Box<[u8]> so allocation layout matches `len` exactly on free.
                    let boxed: Box<[u8]> = bytes.into_boxed_slice();
                    let len = boxed.len();
                    let ptr = Box::into_raw(boxed) as *mut u8;
                    *out_ptr = ptr;
                    *out_len = len;
                    SC_OK
                }
                Err(_) => SC_ERR_PROCESSING,
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }

    /// # Safety
    /// `ptr` and `len` must match values returned by `spectracraft_plugin_export_state_json`.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_free_bytes(ptr: *mut u8, len: usize) {
        if ptr.is_null() || len == 0 {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
        }));
    }

    /// # Safety
    /// `handle` and `data` must be valid for `len` bytes.
    #[no_mangle]
    pub unsafe extern "C" fn spectracraft_plugin_import_state_json(
        handle: *mut SpectraCraftPluginHandle,
        data: *const u8,
        len: usize,
    ) -> i32 {
        if handle.is_null() || (len > 0 && data.is_null()) {
            return SC_ERR_NULL;
        }
        if len > (isize::MAX as usize) {
            return SC_ERR_INVALID_ARG;
        }
        match catch_unwind(AssertUnwindSafe(|| {
            let slice = if len == 0 {
                &[]
            } else {
                std::slice::from_raw_parts(data, len)
            };
            match (&mut *handle).inner.import_state_json(slice) {
                Ok(()) => SC_OK,
                Err(_) => SC_ERR_INVALID_ARG,
            }
        })) {
            Ok(code) => code,
            Err(_) => SC_ERR_PANIC,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daw_plugin_host_defaults_bypass_stages_3_to_5_bit_identically() {
        let host = DawPluginHost::new(48_000, 512).expect("plugin host init");
        assert_eq!(DawPluginHost::descriptor().abi_version, PLUGIN_ABI_VERSION);
        assert_eq!(host.latency_samples(), 0);

        let dry: Vec<f32> = (0..1024)
            .map(|i| (0.35 * (TAU * 440.0 * i as f64 / 48_000.0).sin()) as f32)
            .collect();
        let mut out_mono = vec![0.0_f32; dry.len()];
        let summary = host
            .process_post_dry_mono(&dry, &mut out_mono)
            .expect("mono bypass");
        assert!(summary.bit_identical_to_dry);
        assert!(!summary.original_audio_opened);
        assert_eq!(out_mono, dry);

        let mut out_l = vec![0.0_f32; dry.len()];
        let mut out_r = vec![0.0_f32; dry.len()];
        let st_summary = host
            .process_post_dry_stereo(&dry, &mut out_l, &mut out_r)
            .expect("stereo bypass");
        assert!(st_summary.bit_identical_to_dry);
        assert_eq!(out_l, dry);
        assert_eq!(out_r, dry);
    }

    #[test]
    fn daw_plugin_parameters_roundtrip_and_state_chunk_restores_identically() {
        let mut host = DawPluginHost::new(48_000, 256).expect("init");
        assert_eq!(DawPluginHost::param_specs().len(), PluginParamId::ALL.len());

        // Reject NaN/Inf automation values cleanly
        assert!(host
            .set_param_normalized(PluginParamId::PreampDrive, f64::NAN)
            .is_err());
        assert!(host
            .set_param_plain(PluginParamId::PluginEqLowDb, f64::INFINITY)
            .is_err());

        // Mutate parameters across Stages 1, 3, 4, 5 via normalized DAW automation
        host.set_param_plain(PluginParamId::CharacterTarget, 2.0)
            .unwrap();
        host.set_param_normalized(PluginParamId::MicEnabled, 1.0)
            .unwrap();
        host.set_param_normalized(PluginParamId::PreampDrive, 0.4)
            .unwrap();
        host.set_param_normalized(PluginParamId::RoomEnabled, 1.0)
            .unwrap();
        host.set_param_plain(PluginParamId::RoomPreset, 2.0)
            .unwrap();
        host.set_param_normalized(PluginParamId::PluginSlotEnabled, 1.0)
            .unwrap();
        host.set_param_plain(PluginParamId::PluginSlotModel, 4.0)
            .unwrap();
        host.set_param_plain(PluginParamId::PluginCeilingDbfs, -1.2)
            .unwrap();

        assert!(
            host.latency_samples() > 0,
            "PhaseLimiter reports PDC latency"
        );

        // Save/restore state chunk across fresh plugin instance
        let chunk = host.export_state_json().expect("export state chunk");
        let mut restored = DawPluginHost::new(48_000, 256).expect("restored");
        restored
            .import_state_json(&chunk)
            .expect("import state chunk");
        assert_eq!(restored.snapshot_state(), host.snapshot_state());
        assert_eq!(
            restored.get_param_plain(PluginParamId::CharacterTarget),
            2.0
        );
        assert_eq!(restored.get_param_plain(PluginParamId::MicEnabled), 1.0);
        assert!((restored.get_param_plain(PluginParamId::PreampDrive) - 0.4).abs() < 1e-6);
        assert_eq!(restored.get_param_plain(PluginParamId::RoomPreset), 2.0);
        assert_eq!(
            restored.get_param_plain(PluginParamId::PluginSlotModel),
            4.0
        );
    }

    #[test]
    fn realtime_stage5_streaming_matches_continuous_filtering_across_block_boundaries() {
        let rate = 48_000_u32;
        let signal: Vec<f32> = (0..1024)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.45 * (TAU * 180.0 * t).sin() + 0.25 * (TAU * 6000.0 * t).sin()) as f32
            })
            .collect();

        let mut single_shot = DawPluginHost::new(rate, 1024).expect("single");
        single_shot
            .set_param_plain(PluginParamId::PluginSlotEnabled, 1.0)
            .unwrap();
        single_shot
            .set_param_plain(PluginParamId::PluginSlotModel, 1.0)
            .unwrap();
        single_shot
            .set_param_plain(PluginParamId::PluginEqLowDb, 3.0)
            .unwrap();
        single_shot
            .set_param_plain(PluginParamId::PluginEqHighDb, -2.5)
            .unwrap();

        let mut chunked = DawPluginHost::new(rate, 128).expect("chunked");
        chunked
            .import_state_json(&single_shot.export_state_json().unwrap())
            .unwrap();

        let mut out_full = vec![0.0_f32; signal.len()];
        single_shot
            .process_realtime_stage5_mono(&signal, &mut out_full)
            .expect("full block");

        let mut out_chunked = vec![0.0_f32; signal.len()];
        for (in_blk, out_blk) in signal.chunks(128).zip(out_chunked.chunks_mut(128)) {
            chunked
                .process_realtime_stage5_mono(in_blk, out_blk)
                .expect("128-sample block");
        }

        assert_eq!(
            out_chunked, out_full,
            "stateful streaming Stage 5 GentleEq must be sample-accurate across DAW block boundaries"
        );
    }

    #[test]
    fn param_catalog_bounds_match_embedded_catalog_lengths() {
        let host = DawPluginHost::new(48_000, 256).expect("init");
        let src_spec = param_spec(PluginParamId::SourceIndex);
        let mic_spec = param_spec(PluginParamId::MicCatalogIndex);
        assert_eq!(
            src_spec.max as usize,
            host.engine().source_count() - 1,
            "SourceIndex param max must match embedded source catalog"
        );
        assert_eq!(
            mic_spec.max as usize,
            host.engine().mic_count() - 1,
            "MicCatalogIndex param max must match embedded mic catalog"
        );
    }

    #[test]
    fn realtime_stage5_resets_state_on_rate_change_and_links_stereo_limiter_gain() {
        let mut host = DawPluginHost::new(48_000, 256).expect("init");
        host.set_param_plain(PluginParamId::PluginSlotEnabled, 1.0)
            .unwrap();
        host.set_param_plain(PluginParamId::PluginSlotModel, 1.0)
            .unwrap();
        host.set_param_plain(PluginParamId::PluginEqLowDb, 4.0)
            .unwrap();

        let pulse: Vec<f32> = (0..256).map(|i| if i == 0 { 0.8 } else { 0.0 }).collect();
        let mut warm_out = vec![0.0_f32; 256];
        host.process_realtime_stage5_mono(&pulse, &mut warm_out)
            .unwrap();

        // Changing sample rate (48 kHz -> 96 kHz) must reset EQ/env states as well as limiter rings.
        host.prepare(96_000, 256).unwrap();
        let silence = vec![0.0_f32; 64];
        let mut silent_out = vec![1.0_f32; 64];
        host.process_realtime_stage5_mono(&silence, &mut silent_out)
            .unwrap();
        assert!(
            silent_out.iter().all(|&s| s == 0.0),
            "sample-rate prepare() must clear prior EQ filter memory"
        );

        // Stereo-linked PhaseLimiter must attenuate quiet right channel equally when left peaks.
        host.set_param_plain(PluginParamId::PluginSlotModel, 4.0)
            .unwrap();
        host.set_param_plain(PluginParamId::PluginAmount, 1.0)
            .unwrap();
        host.set_param_plain(PluginParamId::PluginCeilingDbfs, -3.0)
            .unwrap();

        let frames = 1024;
        let mut in_l = vec![0.0_f32; frames];
        let mut in_r = vec![0.0_f32; frames];
        for i in 0..frames {
            let t = i as f64 / 96_000.0;
            in_l[i] = (0.95 * (TAU * 500.0 * t).sin()) as f32;
            in_r[i] = (0.20 * (TAU * 500.0 * t).sin()) as f32;
        }
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        host.process_realtime_stage5_stereo(&in_l, &in_r, &mut out_l, &mut out_r)
            .unwrap();
        let mut ip_l = in_l.clone();
        let mut ip_r = in_r.clone();
        host.reset();
        host.process_realtime_stage5_stereo_in_place(&mut ip_l, &mut ip_r)
            .unwrap();
        assert_eq!(ip_l, out_l);
        assert_eq!(ip_r, out_r);

        // Verify L/R amplitude ratio is preserved on the limited steady-state region (4.75:1).
        let peak_l = out_l[512..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
        let peak_r = out_r[512..].iter().map(|v| v.abs()).fold(0.0_f32, f32::max);
        let ratio = peak_l / peak_r.max(1e-6);
        assert!(
            (ratio - (0.95 / 0.20)).abs() < 0.25,
            "linked stereo PhaseLimiter must preserve L/R balance (~4.75), got {ratio:.3}"
        );
    }

    #[cfg(feature = "plugin-ffi")]
    #[test]
    fn ffi_handles_in_place_buffers_rejects_partial_overlap_and_roundtrips_state() {
        unsafe {
            let h = ffi::spectracraft_plugin_create(48_000, 256);
            assert!(!h.is_null());

            assert_eq!(
                ffi::spectracraft_plugin_set_param_normalized(
                    h,
                    PluginParamId::PluginSlotEnabled as u32,
                    1.0,
                ),
                ffi::SC_OK
            );
            assert_eq!(
                ffi::spectracraft_plugin_set_param_normalized(
                    h,
                    PluginParamId::PluginSlotModel as u32,
                    0.25,
                ),
                ffi::SC_OK
            );

            // In-place mono processing (in == out) must succeed cleanly
            let mut mono = vec![0.25_f32; 128];
            assert_eq!(
                ffi::spectracraft_plugin_process_realtime_stage5_mono(
                    h,
                    mono.as_ptr(),
                    mono.as_mut_ptr(),
                    mono.len(),
                ),
                ffi::SC_OK
            );
            assert_eq!(
                ffi::spectracraft_plugin_process_post_dry_mono(
                    h,
                    mono.as_ptr(),
                    mono.as_mut_ptr(),
                    mono.len(),
                ),
                ffi::SC_OK
            );

            // Partial overlap (in != out, overlapping ranges) must return SC_ERR_INVALID_ARG
            assert_eq!(
                ffi::spectracraft_plugin_process_realtime_stage5_mono(
                    h,
                    mono.as_ptr(),
                    mono.as_mut_ptr().add(1),
                    64,
                ),
                ffi::SC_ERR_INVALID_ARG
            );

            // In-place stereo processing must succeed and cross-channel overlap must fail
            let mut st_l = vec![0.3_f32; 64];
            let mut st_r = vec![-0.3_f32; 64];
            assert_eq!(
                ffi::spectracraft_plugin_process_realtime_stage5_stereo(
                    h,
                    st_l.as_ptr(),
                    st_r.as_ptr(),
                    st_l.as_mut_ptr(),
                    st_r.as_mut_ptr(),
                    64,
                ),
                ffi::SC_OK
            );
            assert_eq!(
                ffi::spectracraft_plugin_process_realtime_stage5_stereo(
                    h,
                    st_l.as_ptr(),
                    st_r.as_ptr(),
                    st_l.as_mut_ptr(),
                    st_l.as_mut_ptr(),
                    64,
                ),
                ffi::SC_ERR_INVALID_ARG
            );

            // Box<[u8]> state export -> import -> free round-trip
            let mut ptr: *mut u8 = std::ptr::null_mut();
            let mut len: usize = 0;
            assert_eq!(
                ffi::spectracraft_plugin_export_state_json(h, &mut ptr, &mut len),
                ffi::SC_OK
            );
            assert!(!ptr.is_null() && len > 0);
            assert_eq!(
                ffi::spectracraft_plugin_import_state_json(h, ptr, len),
                ffi::SC_OK
            );
            ffi::spectracraft_plugin_free_bytes(ptr, len);
            ffi::spectracraft_plugin_destroy(h);
        }
    }

    #[test]
    fn m07_descriptor_is_honest_and_streaming_stage5_is_block_partition_invariant() {
        let desc = PluginDescriptor::canonical();
        assert_eq!(desc.abi_version, PLUGIN_ABI_VERSION);
        assert!(
            !desc.supports_realtime_stages_3_5,
            "Stages 3/4 are offline post-dry only; descriptor must not claim realtime stages 3-5"
        );
        assert!(
            desc.supports_realtime_stage_5,
            "Zero-alloc realtime Stage 5 streaming is supported"
        );

        let rate = 48_000u32;
        let frames = 1024usize;
        let input: Vec<f32> = (0..frames)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                (0.42 * (TAU * 220.0 * t).sin() + 0.18 * (TAU * 3200.0 * t).sin()) as f32
            })
            .collect();

        // Verify block-partition invariance (1x1024 vs 16x64) across all Stage 5 models.
        for model_idx in [1.0_f64, 2.0, 3.0, 4.0] {
            let mut h_full = DawPluginHost::new(rate, 1024).unwrap();
            let mut h_chunk = DawPluginHost::new(rate, 64).unwrap();
            for h in [&mut h_full, &mut h_chunk] {
                h.set_param_plain(PluginParamId::PluginSlotEnabled, 1.0)
                    .unwrap();
                h.set_param_plain(PluginParamId::PluginSlotModel, model_idx)
                    .unwrap();
                h.set_param_plain(PluginParamId::PluginEqLowDb, 3.0)
                    .unwrap();
                h.set_param_plain(PluginParamId::PluginEqHighDb, -2.5)
                    .unwrap();
                h.set_param_plain(PluginParamId::PluginAmount, 0.65)
                    .unwrap();
                h.set_param_plain(PluginParamId::PluginCeilingDbfs, -1.5)
                    .unwrap();
                h.reset();
            }
            let mut out_full = vec![0.0_f32; frames];
            h_full
                .process_realtime_stage5_mono(&input, &mut out_full)
                .unwrap();

            let mut out_chunk = vec![0.0_f32; frames];
            for start in (0..frames).step_by(64) {
                h_chunk
                    .process_realtime_stage5_mono(
                        &input[start..start + 64],
                        &mut out_chunk[start..start + 64],
                    )
                    .unwrap();
            }

            let max_diff = out_full
                .iter()
                .zip(out_chunk.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                max_diff < 1e-6,
                "Stage 5 model {model_idx} must be block-partition invariant (max_diff={max_diff})"
            );

            // Offline vs streaming parity check for deterministic stateful models (GentleEq, SoftDynamics, WarmTube)
            if model_idx <= 3.0 {
                let mut offline = vec![0.0_f32; frames];
                h_full.process_post_dry_mono(&input, &mut offline).unwrap();
                let offline_diff = out_full
                    .iter()
                    .zip(offline.iter())
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0_f32, f32::max);
                assert!(
                    offline_diff < 1e-4,
                    "Stage 5 model {model_idx} offline vs streaming parity drifted (diff={offline_diff})"
                );
            }
        }
    }
}
