/*
 * VectraCraft Universal Input-Side Recorder, XLR/Hi-Z Interface & Microphone OEM Core (v1.1) — ANSI C99 Header
 *
 * SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
 * Commercial Audio Interface, Microphone Silicon, OS Input Driver & OEM Recorder License: LICENSE-COMMERCIAL.md
 *
 * CROSS-PLATFORM XLR/HI-Z AUDIO INTERFACE, MICROPHONE FIRMWARE & 5-OS INPUT DRIVER ABI:
 * Links directly into bare-metal USB-Audio-Class-2 interface interrupts and real-time OS capture callbacks:
 *   0. Silicon: XMOS / ARM Cortex-M7/M33 XLR & 1/4" Hi-Z interfaces, USB-C mics, capture cards, field recorders
 *   1. macOS:   CoreAudio user-space AudioServerPlugIn virtual clean microphone / interface bus
 *   2. Windows: WASAPI Capture-Endpoint System Effect (IAudioProcessingObjectRT::APOProcess)
 *   3. Linux:   PipeWire module-filter-chain Audio/Source real-time LADSPA / SPA virtual source (.so)
 *   4. iOS:     AVAudioEngine / AURemoteIO Bus-1 input tap & USB-C MFi external interface MCU
 *   5. Android: AudioFlinger EFFECT_PRE_PROCESSING input HAL & NDK AAudio input callback
 *
 * REAL-TIME & MEMORY CONTRACT:
 * - Zero dynamic heap allocation (no malloc, no free, no mutexes, no OS syscalls, no libm).
 * - Verified v1.1 static stereo/mono state size: 23056 bytes (22.52 KiB; cap 24576 bytes = 24 KiB).
 * - Total pipeline delay: 640 frames (128 Hermite + lookahead hum clutch + 512 Root-Hann COLA = 13.33 ms @ 48 kHz).
 */

#ifndef VX_UNIVERSAL_CAPTURE_H
#define VX_UNIVERSAL_CAPTURE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define VX_UNIVERSAL_CAPTURE_STATE_MAX_BYTES      24576U
#define VX_UNIVERSAL_CAPTURE_TOTAL_LATENCY_FRAMES 640U
#define VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES         64U
#define VX_UNIVERSAL_CAPTURE_HOP_FRAMES           256U
#define VX_UNIVERSAL_CAPTURE_VXD1_UNITY_U16       65535U
#define VX_UNIVERSAL_CAPTURE_VXD1_HEADER_BYTES    36U

/* Preset selectors for vx_universal_capture_default_config(preset_mode, ...). */
#define VX_CAPTURE_PRESET_SMART_FIELD_AND_OS_MIC     0U
#define VX_CAPTURE_PRESET_STUDIO_ARCHIVAL_PURE_UNITY 1U
#define VX_CAPTURE_PRESET_MUSICIAN_XLR_HIZ_INTERFACE 2U

/* Declare an 8-byte-aligned static capture state buffer inside MCU SRAM or non-paged driver memory. */
#define VX_UNIVERSAL_CAPTURE_DECLARE_STATIC_STATE(var_name) \
    union {                                                 \
        uint64_t align8;                                    \
        uint8_t bytes[VX_UNIVERSAL_CAPTURE_STATE_MAX_BYTES];\
    } var_name

typedef enum VxCaptureOutputHeadroomMode {
    VX_CAPTURE_HEADROOM_FLOAT32_ARCHIVAL  = 0, /* Full +-1.48 recovered crests for 32-bit float WAV/RF64 */
    VX_CAPTURE_HEADROOM_FIXED_POINT_24BIT = 1  /* 3-hop stereo-linked lookahead ceiling (0.985) for 16/24-bit */
} VxCaptureOutputHeadroomMode;

typedef enum VxCaptureContentClass {
    VX_CAPTURE_CLASS_SILENCE          = 0,
    VX_CAPTURE_CLASS_SOLO_SPEECH      = 1, /* Unlocks speech hiss/wind peel & VX-Voice vocal stroke rescue */
    VX_CAPTURE_CLASS_POLYPHONIC_MUSIC = 2, /* Firewall B: locks speech filters off for 100% chord fidelity */
    VX_CAPTURE_CLASS_SIGNALING_TONE   = 3  /* Firewall B: protects emergency chimes, sirens, pitch tones */
} VxCaptureContentClass;

typedef struct VxUniversalCaptureConfig {
    uint32_t sample_rate_hz;             /* Capture clock in Hz (8000 .. 192000, e.g. 48000) */
    uint32_t headroom_mode;              /* VxCaptureOutputHeadroomMode (0 = Float32Archival, 1 = Fixed24Bit) */
    float    auto_speech_cleanup_amount; /* Music-safe solo-speech hiss peel (0.0 .. 0.92; 0.0 = unity) */
    float    speech_wind_rumble_guard;   /* Sub-85 Hz wind/plosive rumble guard on solo speech (0.0 .. 1.0) */
    float    output_safe_ceiling;        /* Fixed-point output rail (0.85 .. 1.00, default 0.985) */
    uint8_t  enable_hermite_declip;      /* 1 = Scale-free C1 Hermite input overload repair, 0 = probe only */
    uint8_t  mono_capsule_mode;          /* 1 = Single mono XLR/Hi-Z/mic jack, 0 = Dual stereo pair */
    uint8_t  enable_hum_canceler;        /* 1 = Phase-Locked 50/60 Hz Hum + 1 kHz USB-Whine Canceler active */
    uint8_t  mains_hz_mode;              /* 0 = Auto-detect 50/60 Hz, 50 = Force 50 Hz, 60 = Force 60 Hz */
} VxUniversalCaptureConfig;

/* Live 256-frame hop telemetry for instant VXD1 Smart-WAV indexing, waveform peaks, and hum-lock status. */
typedef struct VxCaptureHopTelemetry {
    uint32_t hop_sequence;
    uint16_t vocal_weight_u16;           /* VXD1 vocal weight: vocal + trans + resid == 65535 */
    uint16_t transient_weight_u16;       /* VXD1 transient onset weight */
    uint16_t residual_weight_u16;        /* VXD1 complementary residual weight */
    int16_t  peak_left_min_q15;          /* 256-frame Left waveform minimum (-32767 .. +32767) */
    int16_t  peak_left_max_q15;          /* 256-frame Left waveform maximum (-32767 .. +32767) */
    int16_t  peak_right_min_q15;         /* 256-frame Right waveform minimum */
    int16_t  peak_right_max_q15;         /* 256-frame Right waveform maximum */
    uint32_t repaired_clipped_plateaus;  /* Cumulative overloaded converter plateaus healed */
    uint8_t  content_class;              /* VxCaptureContentClass (0 .. 3) */
    uint8_t  allow_vocal_stroke_rescue;  /* 1 strictly on SoloSpeech, 0 on Music/Tones/Silence */
    uint8_t  hop_ready_flag;             /* 1 once first 256-frame hop has completed */
    uint8_t  declip_active_on_hop;       /* 1 when Hermite crest repair fired during this hop */
    uint8_t  detected_mains_hz;          /* 0 = none/unlocked, 50 = 50 Hz grid, 60 = 60 Hz grid */
    uint8_t  hum_canceler_locked;        /* 1 once PLL & 9-harmonic + USB-whine fingerprint are locked */
    uint16_t estimated_hum_rms_q15;      /* Stationary ground-loop + USB-whine RMS amplitude (0 .. 65535) */
} VxCaptureHopTelemetry;

typedef struct VxVxd1HeaderSpec {
    uint64_t total_frames;
    uint32_t sample_rate_hz;
    uint32_t clipped_plateaus;
    float    recommended_headroom_gain;
    uint32_t hop_count;
    uint32_t peak_bucket_count;
    uint16_t channels;
    uint8_t  overall_class;
    uint8_t  declip_applied;
} VxVxd1HeaderSpec;

typedef struct VxUniversalCaptureState VxUniversalCaptureState;

size_t vx_universal_capture_state_size(void);
size_t vx_universal_capture_total_latency_frames(void);

int32_t vx_universal_capture_default_config(
    uint8_t preset_mode,
    uint8_t mono_capsule,
    uint32_t sample_rate_hz,
    VxUniversalCaptureConfig *out_config
);

int32_t vx_universal_capture_init_in_place(
    VxUniversalCaptureState *caller_static_state,
    const VxUniversalCaptureConfig *config
);

int32_t vx_universal_capture_update_config(
    VxUniversalCaptureState *state,
    const VxUniversalCaptureConfig *config
);

void vx_universal_capture_reset(VxUniversalCaptureState *state);

void vx_universal_capture_tick_stereo(
    VxUniversalCaptureState *state,
    float *left_io,
    float *right_io
);

void vx_universal_capture_tick_mono(
    VxUniversalCaptureState *state,
    float *mono_io
);

void vx_universal_capture_process_mono_64(
    VxUniversalCaptureState *state,
    float (*mono_64)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES]
);

void vx_universal_capture_process_planar_64(
    VxUniversalCaptureState *state,
    float (*left_64)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES],
    float (*right_64)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES]
);

void vx_universal_capture_process_interleaved_64(
    VxUniversalCaptureState *state,
    float (*lr_128)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES * 2U]
);

int32_t vx_universal_capture_latest_telemetry(
    const VxUniversalCaptureState *state,
    VxCaptureHopTelemetry *out_telemetry
);

int32_t vx_universal_capture_encode_vxd1_header(
    const VxVxd1HeaderSpec *spec,
    uint8_t (*out_header_36)[VX_UNIVERSAL_CAPTURE_VXD1_HEADER_BYTES]
);

/* Arbitrary-length mono float32 helper (XLR/Hi-Z guitar jacks, USB-C mics, iOS/Android mono input). */
static inline void vx_universal_capture_process_mono(
    VxUniversalCaptureState *state,
    float *mono_io,
    size_t frame_count
) {
    size_t offset = 0U;
    if (!state || !mono_io) {
        return;
    }
    while (offset + VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES <= frame_count) {
        vx_universal_capture_process_mono_64(
            state,
            (float (*)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES])(void *)(mono_io + offset)
        );
        offset += VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES;
    }
    while (offset < frame_count) {
        vx_universal_capture_tick_mono(state, &mono_io[offset]);
        offset += 1U;
    }
}

/* Arbitrary-length planar stereo helper (macOS CoreAudio, Linux PipeWire/LADSPA, iOS AUv3). */
static inline void vx_universal_capture_process_planar(
    VxUniversalCaptureState *state,
    float *left_io,
    float *right_io,
    size_t frame_count
) {
    size_t offset = 0U;
    if (!state || !left_io || !right_io) {
        return;
    }
    while (offset + VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES <= frame_count) {
        vx_universal_capture_process_planar_64(
            state,
            (float (*)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES])(void *)(left_io + offset),
            (float (*)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES])(void *)(right_io + offset)
        );
        offset += VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES;
    }
    while (offset < frame_count) {
        vx_universal_capture_tick_stereo(state, &left_io[offset], &right_io[offset]);
        offset += 1U;
    }
}

/* Arbitrary-length interleaved [L0, R0, L1, R1, ...] helper (Windows WASAPI APO, Android AAudio/HAL). */
static inline void vx_universal_capture_process_interleaved(
    VxUniversalCaptureState *state,
    float *interleaved_lr_io,
    size_t frame_count
) {
    size_t offset = 0U;
    if (!state || !interleaved_lr_io) {
        return;
    }
    while (offset + VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES <= frame_count) {
        vx_universal_capture_process_interleaved_64(
            state,
            (float (*)[VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES * 2U])(void *)(interleaved_lr_io + offset * 2U)
        );
        offset += VX_UNIVERSAL_CAPTURE_BLOCK_FRAMES;
    }
    while (offset < frame_count) {
        vx_universal_capture_tick_stereo(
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

#endif /* VX_UNIVERSAL_CAPTURE_H */
