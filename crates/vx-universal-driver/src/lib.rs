#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

//! # VectraCraft `vx-universal-driver` — Cross-Platform Real-Time System Audio & Speaker Driver Core (v1.0)
//!
//! SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Commercial OEM & OS Driver Production License: `LICENSE-COMMERCIAL.md`
//!
//! ## Six Physical Laws Inside One Zero-Heap `#![cfg_attr(not(feature = "std"), no_std)]` Stereo Callback (`640` Frames = `13.33 ms` @ `48 kHz`)
//! Built to run identically inside:
//! - **macOS** `CoreAudio` user-space `AudioServerPlugIn` (`/Library/Audio/Plug-Ins/HAL/VectraCraftAudio.driver`)
//! - **Windows 10/11** real-time `IAudioProcessingObjectRT::APOProcess` (`sAPO` system effect)
//! - **Linux** `PipeWire` `module-filter-chain` real-time `LADSPA` / `SPA` virtual output sink
//! - **iOS** real-time `AUv3` (`AUAudioUnit.internalRenderBlock`) & `VX Player` `AURemoteIO` / USB-C DAC firmware
//! - **Android** `AudioFlinger` HAL effect (`audio_effect_library_t`) & low-latency NDK `AAudio` callback
//!
//! 1. **Scale-Free Full-Scale Stereo `C1` Cubic-Hermite De-Clipper + `512`-Frame Lookahead DAC Ceiling**:
//!    Uses dimensionless Hermite arch invariance (`T * (m0 - m1)`) to heal `0 dBFS` flat-topped peaks
//!    up to `±1.48` float32 headroom (`0` mutations on unclipped waveforms) while a `3`-hop (`10.67 ms`)
//!    stereo-linked lookahead ceiling glides peaks above `dac_ceiling` (`0.985`) smoothly without
//!    permanent `-3 dB` volume loss and with `0.0000 dB` Left/Right balance shift.
//! 2. **Three-Bucket Sub-Excursion Translator (`Compact 110 Hz`, `MidSize 52 Hz`, `FullRange 20 Hz`)**:
//!    Removes un-radiatable sub-cutoff cone slosh in zero phase and projects phase-locked orthogonal
//!    `2f` and `3f` upper-bass chest harmonics so small and car-door cones stop bottoming out.
//! 3. **Partition-of-Unity Mid/Side Dialogue Focus (`VXD1` `65,535 == 1.0` Direct Handshake)**:
//!    Splits `Mid = 0.5*(L + R)` into Center Vocal Stroke + Complementary Music (`V + (1 - V) == 1.0`)
//!    lifting center speech cleanly over movie explosions or road noise while leaving stereo `Side`
//!    guitars and soundstage `100.00%` untouched (`0.0` focus == bit-exact Dollar-Bill unity).
//! 4. **Rolling `50 ms` Zero-AI Speech-vs.-Music Crossfader**:
//!    Engages background hiss/fan peeling automatically during solo speech (Zoom, podcasts, lectures)
//!    and glides smoothly to zero the instant stereo or polyphonic instrument chords enter.
//! 5. **Attack-Preserving Cone Sustain Guard (Transient-vs.-Sustain Split)**:
//!    Lets `5–8 ms` drumstick and guitar-pick snaps pass at `100%` power while gently taming prolonged
//!    `> 80 ms` cone-rattling bass drones on compact and car-door speakers.
//! 6. **High-to-Low Spectral Cooling Tweeter-Glare Damper (`3.6–9.2 kHz`)**:
//!    Cools narrow persistent metallic breakup spikes after transient decay without dulling broad
//!    natural cymbal shimmer or vocal breath.

#[cfg(test)]
extern crate std;

pub const VX_DRV_DECLIP_LEN: usize = 128;
pub const VX_DRV_FFT_LEN: usize = 512;
pub const VX_DRV_FFT_HOP: usize = VX_DRV_FFT_LEN / 2;
pub const VX_DRV_BINS: usize = VX_DRV_FFT_LEN / 2 + 1;
pub const VX_DRV_BLOCK_FRAMES: usize = 64;

/// Total stereo pipeline delay (`128` Hermite de-clip + `512` Root-Hann COLA = `640` frames = `13.33 ms` @ `48 kHz`).
pub const VX_DRV_TOTAL_LATENCY_FRAMES: usize = VX_DRV_DECLIP_LEN + VX_DRV_FFT_LEN;
/// Upper bound matching `VX_UNIVERSAL_DRIVER_STATE_MAX_BYTES` (`49,152` bytes) in `include/vx_universal_driver.h`.
pub const VX_DRV_STATE_MAX_BYTES: usize = 49_152;

pub mod dsp_stages;
pub mod math_and_types;
pub mod pa_hum_and_touring;

pub use dsp_stages::*;
pub use math_and_types::*;
pub use pa_hum_and_touring::*;

// ============================================================================
// Zero-`unsafe` ANSI C99 Function-Pointer Vtable (`#![forbid(unsafe_code)]`)
// ============================================================================

pub extern "C" fn vx_universal_driver_state_size() -> usize {
    VxUniversalDriverState::state_size_bytes()
}

pub extern "C" fn vx_universal_driver_total_latency_frames() -> usize {
    VX_DRV_TOTAL_LATENCY_FRAMES
}

pub extern "C" fn vx_universal_driver_default_config(
    bucket: VxSpeakerSizeBucket,
    sample_rate_hz: u32,
    out_config: Option<&mut VxUniversalDriverConfig>,
) -> i32 {
    match out_config {
        Some(cfg) => {
            *cfg = VxUniversalDriverConfig::from_bucket(bucket, sample_rate_hz);
            0
        }
        None => -1,
    }
}

pub extern "C" fn vx_universal_driver_init_in_place(
    state_slot: Option<&mut VxUniversalDriverState>,
    config: Option<&VxUniversalDriverConfig>,
) -> i32 {
    match (state_slot, config) {
        (Some(st), Some(cfg)) => {
            *st = VxUniversalDriverState::new(*cfg);
            0
        }
        _ => -1,
    }
}

pub extern "C" fn vx_universal_driver_update_config(
    state_slot: Option<&mut VxUniversalDriverState>,
    config: Option<&VxUniversalDriverConfig>,
) -> i32 {
    match (state_slot, config) {
        (Some(st), Some(cfg)) => {
            st.update_config(*cfg);
            0
        }
        _ => -1,
    }
}

pub extern "C" fn vx_universal_driver_reset(state_slot: Option<&mut VxUniversalDriverState>) {
    if let Some(st) = state_slot {
        st.reset();
    }
}

pub extern "C" fn vx_universal_driver_set_vxd1_vocal_weight(
    state_slot: Option<&mut VxUniversalDriverState>,
    active: u8,
    vocal_weight_u16: u16,
) {
    if let Some(st) = state_slot {
        st.supply_vxd1_vocal_weight_u16(active != 0, vocal_weight_u16);
    }
}

pub extern "C" fn vx_universal_driver_tick_frame(
    state_slot: Option<&mut VxUniversalDriverState>,
    left_io: Option<&mut f32>,
    right_io: Option<&mut f32>,
) {
    if let (Some(st), Some(l), Some(r)) = (state_slot, left_io, right_io) {
        st.tick_stereo(l, r);
    }
}

pub extern "C" fn vx_universal_driver_process_planar_64(
    state_slot: Option<&mut VxUniversalDriverState>,
    left_64: Option<&mut [f32; VX_DRV_BLOCK_FRAMES]>,
    right_64: Option<&mut [f32; VX_DRV_BLOCK_FRAMES]>,
) {
    if let (Some(st), Some(l_blk), Some(r_blk)) = (state_slot, left_64, right_64) {
        st.process_planar_stereo(l_blk, r_blk);
    }
}

pub extern "C" fn vx_universal_driver_process_interleaved_64(
    state_slot: Option<&mut VxUniversalDriverState>,
    lr_128: Option<&mut [f32; VX_DRV_BLOCK_FRAMES * 2]>,
) {
    if let Some(st) = state_slot {
        if let Some(blk) = lr_128 {
            st.process_interleaved_stereo(blk);
        }
    }
}

pub extern "C" fn vx_universal_driver_active_latency_frames(
    state_slot: Option<&VxUniversalDriverState>,
) -> usize {
    match state_slot {
        Some(st) => st.active_latency_frames(),
        None => VX_DRV_TOTAL_LATENCY_FRAMES,
    }
}

pub extern "C" fn vx_universal_driver_feed_terminal_sense(
    state_slot: Option<&mut VxUniversalDriverState>,
    sense_left_v: f32,
    sense_right_v: f32,
    amp_linear_gain: f32,
) {
    if let Some(st) = state_slot {
        st.feed_post_amp_terminal_sense(sense_left_v, sense_right_v, amp_linear_gain);
    }
}

#[repr(C)]
pub struct VxUniversalDriverCAbiVtable {
    pub state_size: extern "C" fn() -> usize,
    pub total_latency_frames: extern "C" fn() -> usize,
    pub default_config:
        extern "C" fn(VxSpeakerSizeBucket, u32, Option<&mut VxUniversalDriverConfig>) -> i32,
    pub init_in_place:
        extern "C" fn(Option<&mut VxUniversalDriverState>, Option<&VxUniversalDriverConfig>) -> i32,
    pub update_config:
        extern "C" fn(Option<&mut VxUniversalDriverState>, Option<&VxUniversalDriverConfig>) -> i32,
    pub reset: extern "C" fn(Option<&mut VxUniversalDriverState>),
    pub set_vxd1_vocal_weight: extern "C" fn(Option<&mut VxUniversalDriverState>, u8, u16),
    pub tick_frame:
        extern "C" fn(Option<&mut VxUniversalDriverState>, Option<&mut f32>, Option<&mut f32>),
    pub process_planar_64: extern "C" fn(
        Option<&mut VxUniversalDriverState>,
        Option<&mut [f32; VX_DRV_BLOCK_FRAMES]>,
        Option<&mut [f32; VX_DRV_BLOCK_FRAMES]>,
    ),
    pub process_interleaved_64: extern "C" fn(
        Option<&mut VxUniversalDriverState>,
        Option<&mut [f32; VX_DRV_BLOCK_FRAMES * 2]>,
    ),
}

pub const VX_UNIVERSAL_DRIVER_C_VTABLE: VxUniversalDriverCAbiVtable = VxUniversalDriverCAbiVtable {
    state_size: vx_universal_driver_state_size,
    total_latency_frames: vx_universal_driver_total_latency_frames,
    default_config: vx_universal_driver_default_config,
    init_in_place: vx_universal_driver_init_in_place,
    update_config: vx_universal_driver_update_config,
    reset: vx_universal_driver_reset,
    set_vxd1_vocal_weight: vx_universal_driver_set_vxd1_vocal_weight,
    tick_frame: vx_universal_driver_tick_frame,
    process_planar_64: vx_universal_driver_process_planar_64,
    process_interleaved_64: vx_universal_driver_process_interleaved_64,
};

// ============================================================================
// Conformance Unit Tests (`cargo test`)
// ============================================================================

#[cfg(all(not(feature = "std"), not(test)))]
#[panic_handler]
fn vx_drv_no_std_panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[cfg(test)]
mod tests;
