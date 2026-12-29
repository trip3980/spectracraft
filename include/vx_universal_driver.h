/*
 * VectraCraft Universal System Audio & Speaker Driver Core (v1.0) — ANSI C99 OS Driver Header
 *
 * SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
 * Commercial OEM & OS Driver Production License: LICENSE-COMMERCIAL.md
 *
 * CROSS-PLATFORM REAL-TIME OS AUDIO DRIVER ABI:
 * Designed to link directly into non-paged / real-time audio callbacks across all 5 major platforms:
 *   1. macOS:   CoreAudio user-space AudioServerPlugIn (/Library/Audio/Plug-Ins/HAL/VectraCraftAudio.driver)
 *   2. Windows: WASAPI System Effect Audio Processing Object (IAudioProcessingObjectRT::APOProcess)
 *   3. Linux:   PipeWire module-filter-chain real-time LADSPA / SPA virtual sink (.so)
 *   4. iOS:     CoreAudio AUv3 Extension (AUAudioUnit.internalRenderBlock) & USB-C MFi DAC MCUs
 *   5. Android: AudioFlinger HAL Effect (audio_effect_library_t) & NDK AAudio low-latency callback
 *
 * REAL-TIME & MEMORY CONTRACT:
 * - Zero dynamic heap allocation (no malloc, no free, no locks, no OS syscalls, no libm).
 * - Fixed static stereo state capacity: VX_UNIVERSAL_DRIVER_STATE_MAX_BYTES (49152 bytes = 48 KiB).
 * - Total pipeline delay: 640 stereo frames (128 Hermite de-clip + 512 Root-Hann COLA = 13.33 ms @ 48 kHz).
 */

#ifndef VX_UNIVERSAL_DRIVER_H
#define VX_UNIVERSAL_DRIVER_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define VX_UNIVERSAL_DRIVER_STATE_MAX_BYTES      49152U
#define VX_UNIVERSAL_DRIVER_TOTAL_LATENCY_FRAMES 640U
#define VX_UNIVERSAL_DRIVER_BLOCK_FRAMES         64U

/* Declare an 8-byte-aligned static stereo driver state buffer inside non-paged driver memory. */
#define VX_UNIVERSAL_DRIVER_DECLARE_STATIC_STATE(var_name) \
    union {                                                \
        uint64_t align8;                                   \
        uint8_t bytes[VX_UNIVERSAL_DRIVER_STATE_MAX_BYTES];\
    } var_name

/* Universal five-bucket physical speaker size selector matching VxSpeakerSizeBucket in Rust. */
typedef enum VxSpeakerSizeBucket {
    VX_SPEAKER_BUCKET_FULL_RANGE_20HZ            = 0, /* Headphones, subwoofers, large floor towers */
    VX_SPEAKER_BUCKET_MIDSIZE_CAR_SOUNDBAR_55HZ  = 1, /* Car doors, TV soundbars, desktop monitors */
    VX_SPEAKER_BUCKET_COMPACT_LAPTOP_MOBILE_112HZ = 2, /* Laptops, tablets, phones, portable speakers */
    VX_SPEAKER_BUCKET_TOURING_CONCERT_LINE_ARRAY_28HZ = 3, /* 96 kHz concert line-array + 18/21-in subs (1.33 ms + PA Hum Shield) */
    VX_SPEAKER_BUCKET_POWERED_STAGE_WEDGE_65HZ        = 4  /* Live stage wedges & powered PA tops (1.33 ms + PA Hum Shield) */
} VxSpeakerSizeBucket;

/* Real-time driver control contract matching #[repr(C)] VxUniversalDriverConfig in Rust. */
typedef struct VxUniversalDriverConfig {
    uint32_t sample_rate_hz;             /* Stream clock in Hz (8000 .. 192000, e.g. 48000) */
    uint32_t speaker_bucket;             /* VxSpeakerSizeBucket (0 = FullRange, 1 = MidSize, 2 = Compact, 3 = Touring, 4 = StageWedge) */
    float    dialogue_focus_gain;        /* Partition-of-Unity center vocal lift (0.0 .. 1.0; 0.0 = unity) */
    float    sub_harmonic_punch_gain;    /* Sub-excursion upper-bass chest translation (0.0 .. 1.0) */
    float    tweeter_glare_cooling_gain; /* High-to-low cooling on narrow 3.6-9.2 kHz spikes (0.0 .. 1.0) */
    float    auto_voice_hiss_peel_amount;/* Rolling 50 ms solo-speech hiss peel (0.0 .. 0.95) */
    float    dac_safe_ceiling;           /* Hardware DAC safe output rail (0.85 .. 1.00, default 0.985) */
    uint8_t  enable_hermite_declip;      /* 1 = scale-free C1 Hermite crest repair active, 0 = bypass */
    uint8_t  vxd1_metadata_active;       /* 1 = VXD1 Smart-WAV vocal weight supplied, 0 = live sensor */
    uint16_t vxd1_vocal_weight_u16;      /* VXD1 Partition-of-Unity vocal weight (0 .. 65535 == 1.0) */
    uint8_t  touring_low_latency_mode;   /* 1 = 1.33 ms @ 96 kHz (or 0.00 ms) Concert Touring path, 0 = 640-frame OS path */
    uint8_t  enable_pa_line_hum_shield;  /* 1 = Law 72 15-harmonic Stage-Snake & DMX Dimmer PA Hum Shield, 0 = off */
    uint8_t  pa_mains_hz_mode;           /* 0 = Auto 50/60 Hz detect, 50 = force 50 Hz, 60 = force 60 Hz */
    uint8_t  reserved_pad;               /* Explicit C99 4-byte struct tail alignment */
} VxUniversalDriverConfig;

typedef struct VxUniversalDriverState VxUniversalDriverState;

size_t vx_universal_driver_state_size(void);
size_t vx_universal_driver_total_latency_frames(void);
size_t vx_universal_driver_active_latency_frames(const VxUniversalDriverState *state);
void vx_universal_driver_feed_terminal_sense(
    VxUniversalDriverState *state,
    float sense_left_v,
    float sense_right_v,
    float amp_linear_gain
);

int32_t vx_universal_driver_default_config(
    VxSpeakerSizeBucket bucket,
    uint32_t sample_rate_hz,
    VxUniversalDriverConfig *out_config
);

int32_t vx_universal_driver_init_in_place(
    VxUniversalDriverState *caller_static_state,
    const VxUniversalDriverConfig *config
);

int32_t vx_universal_driver_update_config(
    VxUniversalDriverState *state,
    const VxUniversalDriverConfig *config
);

void vx_universal_driver_reset(VxUniversalDriverState *state);

void vx_universal_driver_set_vxd1_vocal_weight(
    VxUniversalDriverState *state,
    uint8_t active,
    uint16_t vocal_weight_u16
);

void vx_universal_driver_tick_frame(
    VxUniversalDriverState *state,
    float *left_io,
    float *right_io
);

void vx_universal_driver_process_planar_64(
    VxUniversalDriverState *state,
    float (*left_64)[VX_UNIVERSAL_DRIVER_BLOCK_FRAMES],
    float (*right_64)[VX_UNIVERSAL_DRIVER_BLOCK_FRAMES]
);

void vx_universal_driver_process_interleaved_64(
    VxUniversalDriverState *state,
    float (*lr_128)[VX_UNIVERSAL_DRIVER_BLOCK_FRAMES * 2U]
);

/* Arbitrary-length planar float32 helper (macOS CoreAudio, Linux PipeWire/LADSPA, iOS AUv3). */
static inline void vx_universal_driver_process_planar(
    VxUniversalDriverState *state,
    float *left_io,
    float *right_io,
    size_t frame_count
) {
    size_t offset = 0U;
    if (!state || !left_io || !right_io) {
        return;
    }
    while (offset + VX_UNIVERSAL_DRIVER_BLOCK_FRAMES <= frame_count) {
        vx_universal_driver_process_planar_64(
            state,
            (float (*)[VX_UNIVERSAL_DRIVER_BLOCK_FRAMES])(void *)(left_io + offset),
            (float (*)[VX_UNIVERSAL_DRIVER_BLOCK_FRAMES])(void *)(right_io + offset)
        );
        offset += VX_UNIVERSAL_DRIVER_BLOCK_FRAMES;
    }
    while (offset < frame_count) {
        vx_universal_driver_tick_frame(state, &left_io[offset], &right_io[offset]);
        offset += 1U;
    }
}

/* Arbitrary-length interleaved [L0, R0, L1, R1, ...] float32 helper (Windows APO, Android AAudio/HAL). */
static inline void vx_universal_driver_process_interleaved(
    VxUniversalDriverState *state,
    float *interleaved_lr_io,
    size_t frame_count
) {
    size_t offset = 0U;
    if (!state || !interleaved_lr_io) {
        return;
    }
    while (offset + VX_UNIVERSAL_DRIVER_BLOCK_FRAMES <= frame_count) {
        vx_universal_driver_process_interleaved_64(
            state,
            (float (*)[VX_UNIVERSAL_DRIVER_BLOCK_FRAMES * 2U])(void *)(interleaved_lr_io + offset * 2U)
        );
        offset += VX_UNIVERSAL_DRIVER_BLOCK_FRAMES;
    }
    while (offset < frame_count) {
        vx_universal_driver_tick_frame(
            state,
            &interleaved_lr_io[offset * 2U],
            &interleaved_lr_io[offset * 2U + 1U]
        );
        offset += 1U;
    }
}

#ifdef __cplusplus
}
#endif

#endif /* VX_UNIVERSAL_DRIVER_H */
