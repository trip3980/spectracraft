//! Dual-track Science (`VCSAL-1.0`) vs. Commercial OEM (`LICENSE-COMMERCIAL.md`) download gate,
//! command registry constants, listening reel cue catalog, and embedded verbatim kit documents.

pub const CMD_OPEN_VX_VOICE_LAB: &str = "vx.foundation.open_voice_lab";
pub const CMD_EXPORT_VX_VOICE_OEM_KIT: &str = "vx.foundation.export_voice_oem_kit";
pub const CMD_TOGGLE_VOCAL_STROKE_RESCUE: &str = "vx.audio.toggle_vocal_stroke_rescue";
pub const CMD_TOGGLE_UNIVERSAL_HERMITE_DECLIP: &str = "vx.audio.toggle_universal_hermite_declip";

pub const EMBEDDED_README_START_HERE: &str =
    include_str!("../../../assets/vx_voice_foundation_oem_kit_v3_2/README_START_HERE.md");
pub const EMBEDDED_WHITEPAPER_V3_2: &str = include_str!(
    "../../../assets/vx_voice_foundation_oem_kit_v3_2/docs/VX_Voice_Whitepaper_And_Mathematical_Specification_v3_2.md"
);
pub const EMBEDDED_PRIOR_ART_LEDGER: &str = include_str!(
    "../../../assets/vx_voice_foundation_oem_kit_v3_2/docs/PRIOR_ART_AND_INNOVATION_LEDGER.md"
);
pub const EMBEDDED_LICENSE_VCSAL_1_0: &str =
    include_str!("../../../assets/vx_voice_foundation_oem_kit_v3_2/legal/LICENSE-VCSAL-1.0.md");
pub const EMBEDDED_LICENSE_COMMERCIAL: &str =
    include_str!("../../../assets/vx_voice_foundation_oem_kit_v3_2/legal/LICENSE-COMMERCIAL.md");
pub const EMBEDDED_PERIPHERAL_NOTICE: &str = include_str!(
    "../../../assets/vx_voice_foundation_oem_kit_v3_2/legal/NON_SAFETY_OF_LIFE_PERIPHERAL_NOTICE.txt"
);
pub const EMBEDDED_OEM_C99_HEADER: &str =
    include_str!("../../../assets/vx_voice_foundation_oem_kit_v3_2/include/vx_voice_oem.h");
pub const EMBEDDED_OEM_RUST_NO_STD_SOURCE: &str = concat!(
    "#![no_std]\n#![forbid(unsafe_code)]\n\n",
    "// --- Live Module 1: Deterministic #![no_std] Intrinsics, 512-Pt FFT & OEM Types ---\n",
    include_str!("oem_math_and_types.rs"),
    "\n// --- Live Module 2: Clean-Invariance Physical Vocal-Stroke OEM Engine ---\n",
    include_str!("oem_core.rs"),
    "\n// --- Live Module 3: Conformance Unit Test Suite ---\n",
    include_str!("oem_core_tests.rs"),
);

pub const CHART_FEMALE_REL_PATH: &str =
    "assets/vx_voice_foundation_oem_kit_v3_2/charts/VX_Voice_DollarBill_Comparison_Female.png";
pub const CHART_MALE_REL_PATH: &str =
    "assets/vx_voice_foundation_oem_kit_v3_2/charts/VX_Voice_DollarBill_Comparison_Male.png";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxFoundationLabTab {
    WhitePaperAndDiscovery,
    DollarBillWaveformAndAudioLab,
    PriorArtAndLineage,
    LicensingAndOemKitZip,
}

impl VxFoundationLabTab {
    pub const ALL: [Self; 4] = [
        Self::WhitePaperAndDiscovery,
        Self::DollarBillWaveformAndAudioLab,
        Self::PriorArtAndLineage,
        Self::LicensingAndOemKitZip,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::WhitePaperAndDiscovery => "White Paper & Discovery",
            Self::DollarBillWaveformAndAudioLab => "Dollar-Bill Waveform & Audio Lab",
            Self::PriorArtAndLineage => "Prior-Art & Lineage",
            Self::LicensingAndOemKitZip => "Licensing & OEM Kit (.zip)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxLegalDocPreview {
    Vcsal10,
    CommercialOem,
    PeripheralNotice,
}

impl VxLegalDocPreview {
    pub const ALL: [Self; 3] = [Self::Vcsal10, Self::CommercialOem, Self::PeripheralNotice];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Vcsal10 => "LICENSE-VCSAL-1.0.md",
            Self::CommercialOem => "LICENSE-COMMERCIAL.md",
            Self::PeripheralNotice => "NON_SAFETY_OF_LIFE_PERIPHERAL_NOTICE.txt",
        }
    }

    pub const fn body_text(self) -> &'static str {
        match self {
            Self::Vcsal10 => EMBEDDED_LICENSE_VCSAL_1_0,
            Self::CommercialOem => EMBEDDED_LICENSE_COMMERCIAL,
            Self::PeripheralNotice => EMBEDDED_PERIPHERAL_NOTICE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VxReelCuePoint {
    pub button_label: &'static str,
    pub cue_seconds: f64,
    pub stage_summary: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct VxListeningReelSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub relative_wav_path: &'static str,
    pub cues: &'static [VxReelCuePoint],
}

pub const REEL_1_CUES: [VxReelCuePoint; 3] = [
    VxReelCuePoint {
        button_label: "1. Studio Ref 0:00",
        cue_seconds: 0.00,
        stage_summary: "Wideband studio male reference (r = 0.9995 passthrough baseline)",
    },
    VxReelCuePoint {
        button_label: "2. Noisy Radio 0:04.05",
        cue_seconds: 4.05,
        stage_summary: "Pinched 335-2,900 Hz shipboard radio + clipping + hull rumble + squelch",
    },
    VxReelCuePoint {
        button_label: "3. VX-Voice v3.2 Restored 0:08.10",
        cue_seconds: 8.10,
        stage_summary: "FullRangeLuxurySpeaker restored (0.9487 envelope corr, -92.4 dB pauses)",
    },
];

pub const REEL_2_CUES: [VxReelCuePoint; 3] = [
    VxReelCuePoint {
        button_label: "1. Studio Ref 0:00",
        cue_seconds: 0.00,
        stage_summary: "Wideband studio female reference (r = 0.9996 passthrough baseline)",
    },
    VxReelCuePoint {
        button_label: "2. Noisy Radio 0:04.86",
        cue_seconds: 4.86,
        stage_summary: "Pinched 340-2,850 Hz ATC VHF AM cockpit feed + clipping + static",
    },
    VxReelCuePoint {
        button_label: "3. VX-Voice v3.2 Restored 0:09.72",
        cue_seconds: 9.72,
        stage_summary: "Hop-1 female peak-harmonic restored (r = 0.7824, +0.2 dB F0 accuracy)",
    },
];

pub const REEL_3_CUES: [VxReelCuePoint; 2] = [
    VxReelCuePoint {
        button_label: "1. Before Radio + Static 0:00",
        cue_seconds: 0.00,
        stage_summary: "ARINC 714A SELCAL dual-tone chime + shipboard broadcast over static",
    },
    VxReelCuePoint {
        button_label: "2. After VX-Voice v3.2 0:05.35",
        cue_seconds: 5.35,
        stage_summary:
            "MaritimeCompartmentSpeaker restored (max d2 = 0.0112 pure chime + clear voice)",
    },
];

pub const VX_VOICE_LISTENING_REELS: [VxListeningReelSpec; 3] = [
    VxListeningReelSpec {
        id: "reel-1-male-shipboard",
        title: "Test 1 Male Shipboard (rms — 24-Bit / 48 kHz)",
        subtitle: "\"Author of the danger trail, Philip Steels, et cetera.\"",
        relative_wav_path: "assets/vx_voice_foundation_oem_kit_v3_2/audio/VX_Voice_Test1_Male_Shipboard_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav",
        cues: &REEL_1_CUES,
    },
    VxListeningReelSpec {
        id: "reel-2-female-atc",
        title: "Test 2 Female ATC (clb — 24-Bit / 48 kHz)",
        subtitle: "\"He turned sharply and faced Gregson across the table.\"",
        relative_wav_path: "assets/vx_voice_foundation_oem_kit_v3_2/audio/VX_Voice_Test2_Female_ATC_1_StudioRef_2_NoisyRadio_3_Restored_24Bit.wav",
        cues: &REEL_2_CUES,
    },
    VxListeningReelSpec {
        id: "reel-3-selcal-broadcast",
        title: "Test 3 SELCAL Chime & Shipboard Broadcast (24-Bit / 48 kHz)",
        subtitle: "ARINC 714A dual-tone alert chime invariance + male maritime announcement",
        relative_wav_path: "assets/vx_voice_foundation_oem_kit_v3_2/audio/VX_Voice_Test3_AlertChime_And_ShipboardBroadcast_1_Before_2_Restored_24Bit.wav",
        cues: &REEL_3_CUES,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxFoundationDownloadTrack {
    /// Free non-commercial scientific study, academic teaching, and personal bench tinkering under `VCSAL-1.0`.
    ScienceAndPersonalTinkeringVcsal,
    /// 90-day OEM technical bench evaluation acknowledging paid `LICENSE-COMMERCIAL.md` requirement before commercial shipping.
    CommercialOemEvaluationAndLicensing,
}

impl VxFoundationDownloadTrack {
    pub const fn card_title(self) -> &'static str {
        match self {
            Self::ScienceAndPersonalTinkeringVcsal => {
                "Science, Education & Personal Bench Tinkering (Free — VCSAL-1.0)"
            }
            Self::CommercialOemEvaluationAndLicensing => {
                "Commercial OEM Hardware & Software Evaluation (Paid Production License — LICENSE-COMMERCIAL.md)"
            }
        }
    }

    pub const fn card_summary(self) -> &'static str {
        match self {
            Self::ScienceAndPersonalTinkeringVcsal => {
                "Royalty-free access for university research, classroom teaching, open acoustic benchmarks, and uncompensated personal workbench tinkering."
            }
            Self::CommercialOemEvaluationAndLicensing => {
                "Permits <= 90-day internal OEM bench evaluation; shipping radios, speakers, intercoms, monitors, or commercial software requires an executed Commercial Production License with Robert Malcolm Sawin III / VectraCraft."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VxFoundationGateDecision {
    pub allow_kit_zip_download: bool,
    pub active_license_spdx: &'static str,
    pub status_banner: &'static str,
}

pub const fn evaluate_foundation_download_gate(
    track: VxFoundationDownloadTrack,
    accepted_license_and_peripheral_notice: bool,
) -> VxFoundationGateDecision {
    if !accepted_license_and_peripheral_notice {
        return VxFoundationGateDecision {
            allow_kit_zip_download: false,
            active_license_spdx: "LicenseRef-VectraCraft-Source-Available-1.0",
            status_banner: "Confirm your non-commercial VCSAL-1.0 research terms or commercial OEM licensing acknowledgment plus the Non-Safety-of-Life Peripheral Notice to unlock download.",
        };
    }
    match track {
        VxFoundationDownloadTrack::ScienceAndPersonalTinkeringVcsal => VxFoundationGateDecision {
            allow_kit_zip_download: true,
            active_license_spdx: "LicenseRef-VectraCraft-Source-Available-1.0",
            status_banner: "Unlocked under VCSAL-1.0 for free scientific study, academic research, and personal non-commercial bench experimentation.",
        },
        VxFoundationDownloadTrack::CommercialOemEvaluationAndLicensing => VxFoundationGateDecision {
            allow_kit_zip_download: true,
            active_license_spdx: "LicenseRef-VectraCraft-Commercial-Required",
            status_banner: "Unlocked for 90-day internal OEM bench evaluation; execute LICENSE-COMMERCIAL.md with VectraCraft prior to commercial hardware or software distribution.",
        },
    }
}

/// Panic-free RIFF WAVE PCM (`16-bit` or `24-bit` signed little-endian, standard `0x0001` or
/// `WAVE_FORMAT_EXTENSIBLE` `0xFFFE` with PCM sub-format `0x0001`, `1..=64` channels at
/// `8_000..=384_000 Hz`) reader producing an energy-consistent `1/C` mono `f32` mixdown.
pub fn decode_mono_pcm_riff_wav_f32(bytes: &[u8]) -> Result<(u32, u16, Vec<f32>), String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid RIFF WAVE header on listening reel.".to_owned());
    }
    let mut offset = 12_usize;
    let mut format_tag = 0_u16;
    let mut extensible_subtag = 0_u16;
    let mut channels = 0_u16;
    let mut sample_rate = 0_u32;
    let mut bits_per_sample = 0_u16;
    let mut pcm_slice: Option<&[u8]> = None;

    while offset.saturating_add(8) <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_len = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let body_start = offset + 8;
        let body_end = body_start.saturating_add(chunk_len).min(bytes.len());
        let body = &bytes[body_start..body_end];
        if chunk_id == b"fmt " && body.len() >= 16 {
            format_tag = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            sample_rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            bits_per_sample = u16::from_le_bytes([body[14], body[15]]);
            if format_tag == 0xFFFE && body.len() >= 26 {
                extensible_subtag = u16::from_le_bytes([body[24], body[25]]);
            }
        } else if chunk_id == b"data" {
            pcm_slice = Some(body);
            break;
        }
        let padded = chunk_len.saturating_add(chunk_len & 1);
        offset = body_start.saturating_add(padded);
    }

    let is_pcm_tag = format_tag == 1 || (format_tag == 0xFFFE && extensible_subtag == 1);
    if !is_pcm_tag || channels == 0 || channels > 64 || !(8_000..=384_000).contains(&sample_rate) {
        return Err(format!(
            "Unsupported WAV format (tag=0x{format_tag:04X}, ch={channels}, sr={sample_rate})."
        ));
    }
    let Some(data) = pcm_slice else {
        return Err("Missing RIFF data chunk in listening reel.".to_owned());
    };
    let ch = usize::from(channels);
    let inv_ch = 1.0_f32 / (ch as f32);
    let mut out = Vec::new();
    match bits_per_sample {
        24 => {
            let frame_bytes = 3_usize.saturating_mul(ch);
            for frame in data.chunks_exact(frame_bytes) {
                let mut acc = 0.0_f32;
                for c in 0..ch {
                    let b = c * 3;
                    let raw_i32 = (i32::from(frame[b])
                        | (i32::from(frame[b + 1]) << 8)
                        | (i32::from(frame[b + 2]) << 16))
                        << 8
                        >> 8;
                    let s = (raw_i32 as f32) / 8_388_608.0_f32;
                    if s.is_finite() {
                        acc += s.clamp(-1.0, 1.0);
                    }
                }
                out.push((acc * inv_ch).clamp(-1.0, 1.0));
            }
        }
        16 => {
            let frame_bytes = 2_usize.saturating_mul(ch);
            for frame in data.chunks_exact(frame_bytes) {
                let mut acc = 0.0_f32;
                for c in 0..ch {
                    let b = c * 2;
                    let raw_i16 = i16::from_le_bytes([frame[b], frame[b + 1]]);
                    acc += f32::from(raw_i16) / 32_768.0_f32;
                }
                out.push((acc * inv_ch).clamp(-1.0, 1.0));
            }
        }
        other => {
            return Err(format!("Unsupported PCM bit depth {other}-bit."));
        }
    }
    if out.is_empty() {
        return Err("Decoded WAV reel contains zero audio frames.".to_owned());
    }
    Ok((sample_rate, bits_per_sample, out))
}
