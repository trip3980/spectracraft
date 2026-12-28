//! Voice-only Stage-0 pre-ingest and post-stem Vocal Stroke Rescue gate
//! plus 608-sample latency-aligned offline buffer conditioning.

use crate::oem_core::{
    VxOemEndpointProfile, VxVoiceOemConfig, VxVoiceOemState, VX_TOTAL_LATENCY_SAMPLES,
};

pub const ALL_VX_OEM_ENDPOINT_PROFILES: [VxOemEndpointProfile; 4] = [
    VxOemEndpointProfile::FullRangeLuxurySpeaker,
    VxOemEndpointProfile::MaritimeCompartmentSpeaker,
    VxOemEndpointProfile::CompactTransceiverSpeaker,
    VxOemEndpointProfile::VoiceLoggingRecorder,
];

pub const fn vx_endpoint_profile_label(profile: VxOemEndpointProfile) -> &'static str {
    match profile {
        VxOemEndpointProfile::FullRangeLuxurySpeaker => {
            "Full-Range Studio / Luxury Speaker (45 Hz)"
        }
        VxOemEndpointProfile::MaritimeCompartmentSpeaker => "Maritime / Wardroom Monitor (82 Hz)",
        VxOemEndpointProfile::CompactTransceiverSpeaker => "Compact Transceiver Speaker (250 Hz)",
        VxOemEndpointProfile::VoiceLoggingRecorder => "Voice-Logging Forensic Recorder (55 Hz)",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxTrackContentKind {
    IsolatedSpeechOrDialogue,
    IsolatedVocalStem,
    PolyphonicInstrumentTrack,
    FullMixedMusicMaster,
}

impl VxTrackContentKind {
    pub const ALL: [Self; 4] = [
        Self::IsolatedSpeechOrDialogue,
        Self::IsolatedVocalStem,
        Self::PolyphonicInstrumentTrack,
        Self::FullMixedMusicMaster,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::IsolatedSpeechOrDialogue => "Isolated Speech / Dialogue",
            Self::IsolatedVocalStem => "Isolated Vocal Stem",
            Self::PolyphonicInstrumentTrack => "Polyphonic Instrument Track",
            Self::FullMixedMusicMaster => "Full Mixed Music Master",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxPipelineStage {
    Stage0PreIngest,
    PostStemSeparation,
    MasterBus,
}

impl VxPipelineStage {
    pub const ALL: [Self; 3] = [
        Self::Stage0PreIngest,
        Self::PostStemSeparation,
        Self::MasterBus,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stage0PreIngest => "Stage-0 Pre-Ingest",
            Self::PostStemSeparation => "Post-Stem Separation",
            Self::MasterBus => "Master Mix Bus",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxVocalRescueRejection {
    PolyphonicInstrumentsUnsupported,
    FullMixRequiresStemSeparationFirst,
    MasterBusStageUnsupported,
}

impl VxVocalRescueRejection {
    pub const fn user_message(self) -> &'static str {
        match self {
            Self::PolyphonicInstrumentsUnsupported => {
                "VX-Voice models single-throat human vocal-fold closure and mouth air; sustained instrument chords (> 512 ms) and percussion belong to resonant-body processing."
            }
            Self::FullMixRequiresStemSeparationFirst => {
                "Bypass VX-Voice at full-song import; separate stems first and apply Vocal Stroke Rescue strictly to the isolated Vocal Stem."
            }
            Self::MasterBusStageUnsupported => {
                "Run VX-Voice at Stage-0 Pre-Ingest on standalone speech or immediately after stem separation on isolated vocals, never on the master mix bus."
            }
        }
    }
}

pub const fn verify_vocal_stroke_rescue_stage(
    content_kind: VxTrackContentKind,
    stage: VxPipelineStage,
) -> Result<(), VxVocalRescueRejection> {
    match stage {
        VxPipelineStage::MasterBus => Err(VxVocalRescueRejection::MasterBusStageUnsupported),
        VxPipelineStage::Stage0PreIngest | VxPipelineStage::PostStemSeparation => {
            match content_kind {
                VxTrackContentKind::IsolatedSpeechOrDialogue
                | VxTrackContentKind::IsolatedVocalStem => Ok(()),
                VxTrackContentKind::PolyphonicInstrumentTrack => {
                    Err(VxVocalRescueRejection::PolyphonicInstrumentsUnsupported)
                }
                VxTrackContentKind::FullMixedMusicMaster => {
                    Err(VxVocalRescueRejection::FullMixRequiresStemSeparationFirst)
                }
            }
        }
    }
}

/// Offline file conditioning helper for VectraCraft Studio and Player:
/// Processes `mono_samples` through `VxVoiceOemState`, sanitizes non-finite input samples,
/// and compensates the exact `VX_TOTAL_LATENCY_SAMPLES` (`608` samples) lookahead so output
/// length and sample alignment match the input sample-for-sample (`N` samples in -> `N` aligned samples out).
pub fn process_mono_voice_clip_latency_aligned(
    mono_samples: &[f32],
    sample_rate_hz: u32,
    profile: VxOemEndpointProfile,
) -> Vec<f32> {
    if mono_samples.is_empty() {
        return Vec::new();
    }
    let cfg = VxVoiceOemConfig::from_profile(profile, sample_rate_hz);
    let mut state = VxVoiceOemState::new(cfg);

    let total_len = mono_samples.len().saturating_add(VX_TOTAL_LATENCY_SAMPLES);
    let mut padded = Vec::with_capacity(total_len);
    for &sample in mono_samples {
        padded.push(if sample.is_finite() { sample } else { 0.0 });
    }
    padded.resize(total_len, 0.0);

    state.process_block(&mut padded);
    let mut aligned =
        padded[VX_TOTAL_LATENCY_SAMPLES..VX_TOTAL_LATENCY_SAMPLES + mono_samples.len()].to_vec();
    for out_slot in &mut aligned {
        if !out_slot.is_finite() {
            *out_slot = 0.0;
        }
    }
    aligned
}
