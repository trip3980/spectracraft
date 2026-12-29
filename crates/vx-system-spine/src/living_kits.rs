// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Living Self-Updating 4-Kit Foundation Registry (`Law 69`) & C99/Rust ABI Drift Referee.
//!
//! Pulls live workspace sources, C99 headers, 5-OS & MCU specifications, legal licenses,
//! `PRIOR_ART_AND_INNOVATION_LEDGER.md`, and canonical `WHITEPAPER.md` (`Volumes I–VIII, Laws 1–70`)
//! directly at compile time via `include_str!` so every exported OEM `.zip` kit updates
//! automatically whenever any engine, driver, microphone, walkie-talkie, or recorder crate evolves.

use vx_recorder::{ieee_crc32, VXD1_UNITY_WEIGHT_U16};
use vx_universal_capture::{
    VxUniversalCaptureState, VX_CAP_STATE_MAX_BYTES, VX_CAP_TOTAL_LATENCY_FRAMES,
    VX_CAP_VXD1_UNITY_U16,
};
use vx_universal_driver::{VxUniversalDriverState, VX_DRV_TOTAL_LATENCY_FRAMES};
use vx_voice_oem::{
    build_deterministic_pkzip as build_pkzip_checked, VxKitArchiveEntry, VxKitZipError,
    EMBEDDED_OEM_C99_HEADER, EMBEDDED_OEM_RUST_NO_STD_SOURCE, EMBEDDED_PERIPHERAL_NOTICE,
    EMBEDDED_WHITEPAPER_V3_2,
};

/// Canonical Eight-Volume Master White Paper (`Volumes I–VIII, Laws 1–70`) & governance ledgers.
pub const LIVE_UNIFIED_MASTER_WHITEPAPER_MD: &str = include_str!("../../../WHITEPAPER.md");
pub const LIVE_PRIOR_ART_LEDGER_MD: &str =
    include_str!("../../../PRIOR_ART_AND_INNOVATION_LEDGER.md");
pub const LIVE_VCSAL_1_0_LICENSE_MD: &str = include_str!("../../../LICENSE");
pub const LIVE_COMMERCIAL_LICENSE_MD: &str = include_str!("../../../LICENSE-COMMERCIAL.md");

/// Live C99 headers and 5-OS / MCU specifications synchronized directly with root `include/` & `docs/`.
pub const LIVE_UNIVERSAL_DRIVER_C_HEADER: &str =
    include_str!("../../../include/vx_universal_driver.h");
pub const LIVE_UNIVERSAL_DRIVER_SPEC_MD: &str = include_str!(
    "../../../docs/VX_Universal_Driver_5_Platform_OS_Bindings_And_Mathematical_Spec.md"
);
pub const LIVE_UNIVERSAL_CAPTURE_C_HEADER: &str =
    include_str!("../../../include/vx_universal_capture.h");
pub const LIVE_UNIVERSAL_CAPTURE_SPEC_MD: &str =
    include_str!("../../../docs/VX_Universal_Capture_OEM_And_5_OS_Bindings_Spec.md");

/// Live crate Rust sources embedded via `include_str!` so kits never ship stale snapshots.
pub const LIVE_VOICE_ENGINE_PRIMITIVES_RS: &str =
    include_str!("../../vx-voice-oem/src/engine_primitives.rs");

pub const LIVE_DRIVER_LIB_RS: &str = include_str!("../../vx-universal-driver/src/lib.rs");
pub const LIVE_DRIVER_MATH_RS: &str =
    include_str!("../../vx-universal-driver/src/math_and_types.rs");
pub const LIVE_DRIVER_DSP_RS: &str = include_str!("../../vx-universal-driver/src/dsp_stages.rs");
pub const LIVE_DRIVER_PA_TOURING_RS: &str =
    include_str!("../../vx-universal-driver/src/pa_hum_and_touring.rs");

pub const LIVE_CAPTURE_LIB_RS: &str = include_str!("../../vx-universal-capture/src/lib.rs");
pub const LIVE_CAPTURE_MATH_RS: &str =
    include_str!("../../vx-universal-capture/src/math_and_types.rs");
pub const LIVE_CAPTURE_HUM_RS: &str =
    include_str!("../../vx-universal-capture/src/hum_and_whine.rs");
pub const LIVE_CAPTURE_CORE_RS: &str =
    include_str!("../../vx-universal-capture/src/capture_core.rs");

pub const LIVE_RECORDER_LIB_RS: &str = include_str!("../../vx-recorder/src/lib.rs");
pub const LIVE_RECORDER_CLOCK_RS: &str = include_str!("../../vx-recorder/src/clock_and_ring.rs");
pub const LIVE_RECORDER_TRANSPORT_RS: &str =
    include_str!("../../vx-recorder/src/transport_and_fs.rs");
pub const LIVE_RECORDER_VXD1_RS: &str = include_str!("../../vx-recorder/src/vxd1_and_hermite.rs");
pub const LIVE_RECORDER_SESSION_RS: &str = include_str!("../../vx-recorder/src/session_and_wav.rs");

pub const LIVE_SYSTEM_SPINE_LIB_RS: &str = include_str!("lib.rs");
pub const LIVE_SYSTEM_SPINE_KITS_RS: &str = include_str!("living_kits.rs");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VxFoundationKitId {
    /// Kit 1: Walkie-Talkie, Two-Way Radio & Comms Microphone/Speaker Silicon (`VX-Voice` v3.2 + Shared Primitives).
    Kit1VxVoiceCommsOem,
    /// Kit 2: 5-OS System Output & Luxury/Automotive Speaker Driver (`VX-Universal-Driver` v1.0).
    Kit2VxUniversalSpeakerDriver,
    /// Kit 3: XLR/Hi-Z Audio Interface, USB-C Mic Silicon, Capture Card & 5-OS Input (`VX-Universal-Capture` v1.1).
    Kit3VxUniversalInputCapture,
    /// Kit 4: SoundCraft-Compatible `VXD1` Smart-WAV Recorder & Unified Studio Spine (`VX-Recorder` v1.0 + `Spine`).
    Kit4VxUnifiedRecorderAndSpine,
}

impl VxFoundationKitId {
    pub const ALL: [Self; 4] = [
        Self::Kit1VxVoiceCommsOem,
        Self::Kit2VxUniversalSpeakerDriver,
        Self::Kit3VxUniversalInputCapture,
        Self::Kit4VxUnifiedRecorderAndSpine,
    ];

    pub const fn archive_filename(self) -> &'static str {
        match self {
            Self::Kit1VxVoiceCommsOem => "VX_Voice_Comms_And_Radio_OEM_Living_Kit.zip",
            Self::Kit2VxUniversalSpeakerDriver => {
                "VX_Universal_Driver_5_OS_And_Speaker_Living_Kit.zip"
            }
            Self::Kit3VxUniversalInputCapture => {
                "VX_Universal_Capture_XLR_HiZ_Mic_And_5_OS_Living_Kit.zip"
            }
            Self::Kit4VxUnifiedRecorderAndSpine => {
                "VX_SoundCraft_VXD1_Recorder_And_Unified_Spine_Living_Kit.zip"
            }
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Kit1VxVoiceCommsOem => "Kit 1: VX-Voice v3.2 Radio & Comms Silicon",
            Self::Kit2VxUniversalSpeakerDriver => {
                "Kit 2: VX-Universal-Driver v1.0 (5-OS & Speakers)"
            }
            Self::Kit3VxUniversalInputCapture => {
                "Kit 3: VX-Universal-Capture v1.1 (XLR/Hi-Z Hum & Mics)"
            }
            Self::Kit4VxUnifiedRecorderAndSpine => "Kit 4: VX-Recorder v1.0 & Unified Studio Spine",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VxAbiSyncError {
    MissingCDefine(&'static str),
    CDefineParseFailed(&'static str),
    StateExceedsC99Macro {
        component: &'static str,
        rust_bytes: usize,
        c_macro_bytes: usize,
    },
    LatencyMismatch {
        component: &'static str,
        rust_frames: usize,
        c_macro_frames: usize,
    },
    UnityConstantMismatch {
        c_macro_val: usize,
    },
    PkzipAssemblyFailed(VxKitZipError),
}

pub(crate) fn parse_c_define_usize(
    header_src: &str,
    macro_name: &'static str,
) -> Result<usize, VxAbiSyncError> {
    for line in header_src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#define ") {
            let rest_trimmed = rest.trim_start();
            if let Some(after_name) = rest_trimmed.strip_prefix(macro_name) {
                if after_name.starts_with(char::is_whitespace) {
                    let token = after_name
                        .split_whitespace()
                        .next()
                        .ok_or(VxAbiSyncError::MissingCDefine(macro_name))?;
                    let digits = token.trim_end_matches(['U', 'u', 'L', 'l']);
                    return digits
                        .parse::<usize>()
                        .map_err(|_| VxAbiSyncError::CDefineParseFailed(macro_name));
                }
            }
        }
    }
    Err(VxAbiSyncError::MissingCDefine(macro_name))
}

/// Runtime and test-time referee ensuring C99 `.h` files, `#![no_std]` Rust cores, and `VXD1`
/// `65,535 == 1.0` Partition-of-Unity constants across Driver, Capture, and Recorder never drift.
pub fn verify_living_system_abi_and_kit_sync() -> Result<(), VxAbiSyncError> {
    let drv_rust_bytes = VxUniversalDriverState::state_size_bytes();
    let drv_c_bytes = parse_c_define_usize(
        LIVE_UNIVERSAL_DRIVER_C_HEADER,
        "VX_UNIVERSAL_DRIVER_STATE_MAX_BYTES",
    )?;
    if drv_rust_bytes > drv_c_bytes {
        return Err(VxAbiSyncError::StateExceedsC99Macro {
            component: "vx-universal-driver",
            rust_bytes: drv_rust_bytes,
            c_macro_bytes: drv_c_bytes,
        });
    }

    let drv_c_lat = parse_c_define_usize(
        LIVE_UNIVERSAL_DRIVER_C_HEADER,
        "VX_UNIVERSAL_DRIVER_TOTAL_LATENCY_FRAMES",
    )?;
    if VX_DRV_TOTAL_LATENCY_FRAMES != drv_c_lat {
        return Err(VxAbiSyncError::LatencyMismatch {
            component: "vx-universal-driver",
            rust_frames: VX_DRV_TOTAL_LATENCY_FRAMES,
            c_macro_frames: drv_c_lat,
        });
    }

    let cap_rust_bytes = VxUniversalCaptureState::state_size_bytes();
    let cap_c_bytes = parse_c_define_usize(
        LIVE_UNIVERSAL_CAPTURE_C_HEADER,
        "VX_UNIVERSAL_CAPTURE_STATE_MAX_BYTES",
    )?;
    if cap_rust_bytes > cap_c_bytes || cap_c_bytes != VX_CAP_STATE_MAX_BYTES {
        return Err(VxAbiSyncError::StateExceedsC99Macro {
            component: "vx-universal-capture",
            rust_bytes: cap_rust_bytes,
            c_macro_bytes: cap_c_bytes,
        });
    }

    let cap_c_lat = parse_c_define_usize(
        LIVE_UNIVERSAL_CAPTURE_C_HEADER,
        "VX_UNIVERSAL_CAPTURE_TOTAL_LATENCY_FRAMES",
    )?;
    if VX_CAP_TOTAL_LATENCY_FRAMES != cap_c_lat {
        return Err(VxAbiSyncError::LatencyMismatch {
            component: "vx-universal-capture",
            rust_frames: VX_CAP_TOTAL_LATENCY_FRAMES,
            c_macro_frames: cap_c_lat,
        });
    }

    let cap_c_unity = parse_c_define_usize(
        LIVE_UNIVERSAL_CAPTURE_C_HEADER,
        "VX_UNIVERSAL_CAPTURE_VXD1_UNITY_U16",
    )?;
    if cap_c_unity != usize::from(VXD1_UNITY_WEIGHT_U16)
        || VX_CAP_VXD1_UNITY_U16 != VXD1_UNITY_WEIGHT_U16
    {
        return Err(VxAbiSyncError::UnityConstantMismatch {
            c_macro_val: cap_c_unity,
        });
    }

    Ok(())
}

fn build_live_provenance_json(kit_id: VxFoundationKitId, files: &[(&str, &[u8])]) -> String {
    let mut manifest = String::with_capacity(2048);
    manifest.push_str("{\n");
    manifest.push_str(&format!(
        "  \"kit_archive\": \"{}\",\n",
        kit_id.archive_filename()
    ));
    manifest.push_str("  \"auto_synced_via_compile_time_include_str\": true,\n");
    manifest.push_str("  \"unified_whitepaper_volumes\": \"Volumes I-VIII (Laws 1-70)\",\n");
    manifest.push_str(&format!(
        "  \"live_driver_stereo_sram_bytes\": {},\n",
        VxUniversalDriverState::state_size_bytes()
    ));
    manifest.push_str(&format!(
        "  \"live_capture_stereo_sram_bytes\": {},\n",
        VxUniversalCaptureState::state_size_bytes()
    ));
    manifest.push_str(&format!(
        "  \"shared_total_latency_frames\": {},\n",
        VX_CAP_TOTAL_LATENCY_FRAMES
    ));
    manifest.push_str(&format!(
        "  \"vxd1_partition_of_unity_u16\": {},\n",
        VXD1_UNITY_WEIGHT_U16
    ));
    manifest.push_str("  \"bundled_files\": [\n");
    for (idx, &(path, payload)) in files.iter().enumerate() {
        let crc = ieee_crc32(payload);
        let comma = if idx + 1 < files.len() { "," } else { "" };
        manifest.push_str(&format!(
            "    {{ \"path\": \"{path}\", \"bytes\": {}, \"crc32_hex\": \"{crc:08x}\" }}{comma}\n",
            payload.len()
        ));
    }
    manifest.push_str("  ]\n}\n");
    manifest
}

/// Builds any of the 4 Living Foundation `.zip` Kits directly from the live compiled workspace
/// crates and canonical `WHITEPAPER.md` (`Volumes I–VIII, Laws 1–70`), verifying C99/Rust ABI
/// synchronization first so zero stale files or drifted headers ever ship.
pub fn export_living_foundation_kit_zip(
    kit_id: VxFoundationKitId,
    optional_vx_voice_oem_rs: Option<&[u8]>,
    optional_vx_voice_h: Option<&[u8]>,
) -> Result<Vec<u8>, VxAbiSyncError> {
    verify_living_system_abi_and_kit_sync()?;

    let mut files: Vec<(&str, &[u8])> = Vec::new();
    match kit_id {
        VxFoundationKitId::Kit1VxVoiceCommsOem => {
            let voice_rs =
                optional_vx_voice_oem_rs.unwrap_or(EMBEDDED_OEM_RUST_NO_STD_SOURCE.as_bytes());
            let voice_h = optional_vx_voice_h.unwrap_or(EMBEDDED_OEM_C99_HEADER.as_bytes());
            files.push(("src/vx_voice_oem.rs", voice_rs));
            files.push((
                "src/engine_primitives.rs",
                LIVE_VOICE_ENGINE_PRIMITIVES_RS.as_bytes(),
            ));
            files.push(("include/vx_voice_oem.h", voice_h));
            files.push((
                "docs/VX_Voice_Whitepaper_And_Mathematical_Specification_v3_2.md",
                EMBEDDED_WHITEPAPER_V3_2.as_bytes(),
            ));
            files.push((
                "src/vx_universal_capture/lib.rs",
                LIVE_CAPTURE_LIB_RS.as_bytes(),
            ));
            files.push((
                "src/vx_universal_capture/math_and_types.rs",
                LIVE_CAPTURE_MATH_RS.as_bytes(),
            ));
            files.push((
                "src/vx_universal_capture/hum_and_whine.rs",
                LIVE_CAPTURE_HUM_RS.as_bytes(),
            ));
            files.push((
                "src/vx_universal_capture/capture_core.rs",
                LIVE_CAPTURE_CORE_RS.as_bytes(),
            ));
            files.push((
                "include/vx_universal_capture.h",
                LIVE_UNIVERSAL_CAPTURE_C_HEADER.as_bytes(),
            ));
            files.push((
                "legal/NON_SAFETY_OF_LIFE_PERIPHERAL_NOTICE.txt",
                EMBEDDED_PERIPHERAL_NOTICE.as_bytes(),
            ));
        }
        VxFoundationKitId::Kit2VxUniversalSpeakerDriver => {
            files.push(("src/lib.rs", LIVE_DRIVER_LIB_RS.as_bytes()));
            files.push(("src/math_and_types.rs", LIVE_DRIVER_MATH_RS.as_bytes()));
            files.push(("src/dsp_stages.rs", LIVE_DRIVER_DSP_RS.as_bytes()));
            files.push((
                "src/pa_hum_and_touring.rs",
                LIVE_DRIVER_PA_TOURING_RS.as_bytes(),
            ));
            files.push((
                "include/vx_universal_driver.h",
                LIVE_UNIVERSAL_DRIVER_C_HEADER.as_bytes(),
            ));
            files.push((
                "docs/VX_Universal_Driver_5_Platform_OS_Bindings_And_Mathematical_Spec.md",
                LIVE_UNIVERSAL_DRIVER_SPEC_MD.as_bytes(),
            ));
        }
        VxFoundationKitId::Kit3VxUniversalInputCapture => {
            files.push(("src/lib.rs", LIVE_CAPTURE_LIB_RS.as_bytes()));
            files.push(("src/math_and_types.rs", LIVE_CAPTURE_MATH_RS.as_bytes()));
            files.push(("src/hum_and_whine.rs", LIVE_CAPTURE_HUM_RS.as_bytes()));
            files.push(("src/capture_core.rs", LIVE_CAPTURE_CORE_RS.as_bytes()));
            files.push((
                "include/vx_universal_capture.h",
                LIVE_UNIVERSAL_CAPTURE_C_HEADER.as_bytes(),
            ));
            files.push((
                "docs/VX_Universal_Capture_OEM_And_5_OS_Bindings_Spec.md",
                LIVE_UNIVERSAL_CAPTURE_SPEC_MD.as_bytes(),
            ));
        }
        VxFoundationKitId::Kit4VxUnifiedRecorderAndSpine => {
            files.push(("src/vx_recorder/lib.rs", LIVE_RECORDER_LIB_RS.as_bytes()));
            files.push((
                "src/vx_recorder/clock_and_ring.rs",
                LIVE_RECORDER_CLOCK_RS.as_bytes(),
            ));
            files.push((
                "src/vx_recorder/transport_and_fs.rs",
                LIVE_RECORDER_TRANSPORT_RS.as_bytes(),
            ));
            files.push((
                "src/vx_recorder/vxd1_and_hermite.rs",
                LIVE_RECORDER_VXD1_RS.as_bytes(),
            ));
            files.push((
                "src/vx_recorder/session_and_wav.rs",
                LIVE_RECORDER_SESSION_RS.as_bytes(),
            ));
            files.push((
                "src/vx_system_spine/lib.rs",
                LIVE_SYSTEM_SPINE_LIB_RS.as_bytes(),
            ));
            files.push((
                "src/vx_system_spine/living_kits.rs",
                LIVE_SYSTEM_SPINE_KITS_RS.as_bytes(),
            ));
            files.push((
                "include/vx_universal_capture.h",
                LIVE_UNIVERSAL_CAPTURE_C_HEADER.as_bytes(),
            ));
            files.push((
                "include/vx_universal_driver.h",
                LIVE_UNIVERSAL_DRIVER_C_HEADER.as_bytes(),
            ));
        }
    }

    // Every Living OEM Kit automatically carries the Unified Eight-Volume Master White Paper (Laws 1-70),
    // the Clean-Room Prior-Art & Innovation Ledger, and both VCSAL-1.0 & Commercial licenses.
    files.push((
        "docs/VECTRACRAFT_UNIFIED_MASTER_WHITEPAPER_LAWS_1_TO_70.md",
        LIVE_UNIFIED_MASTER_WHITEPAPER_MD.as_bytes(),
    ));
    files.push((
        "docs/PRIOR_ART_AND_INNOVATION_LEDGER.md",
        LIVE_PRIOR_ART_LEDGER_MD.as_bytes(),
    ));
    files.push((
        "legal/LICENSE-VCSAL-1.0.md",
        LIVE_VCSAL_1_0_LICENSE_MD.as_bytes(),
    ));
    files.push((
        "legal/LICENSE-COMMERCIAL.md",
        LIVE_COMMERCIAL_LICENSE_MD.as_bytes(),
    ));

    let provenance_json = build_live_provenance_json(kit_id, &files);
    files.push((
        "KIT_PROVENANCE_AND_ABI_MANIFEST.json",
        provenance_json.as_bytes(),
    ));

    let entries: Vec<VxKitArchiveEntry<'_>> = files
        .iter()
        .map(|&(relative_path, payload)| VxKitArchiveEntry {
            relative_path,
            payload,
        })
        .collect();

    build_pkzip_checked(&entries).map_err(VxAbiSyncError::PkzipAssemblyFailed)
}
