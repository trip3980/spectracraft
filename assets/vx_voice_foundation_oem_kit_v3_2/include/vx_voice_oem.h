/*
 * VectraCraft VX-Voice OEM Reference Starter Kit (v3.2) — ANSI C99 Factory Integration Header
 *
 * SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
 * Commercial OEM Production License: LICENSE-COMMERCIAL.md
 *
 * NON-SAFETY-OF-LIFE PERIPHERAL NOTICE:
 * Designed strictly for non-mission-critical peripheral active speakers, maritime wardroom and
 * workshop monitors, aviation crew-lounge monitors, portable walkie-talkie transducers, and
 * voice-logging recorders. Not certified for primary safety-of-life avionics or primary emergency
 * alarm circuits. Preserves SELCAL (ARINC 714A), DTMF, and steady alarm chimes via single-wire
 * phase-continuous dual-tone unity pass-through (with 3rd-peak glottal harmonic veto so human
 * speech never triggers tone lock) while peeling out-of-band hull rumble and RF static.
 *
 * CLEAN-INVARIANCE ("DOLLAR-BILL") & ZERO-HICCUP PHYSICAL VOCAL-STROKE ARCHITECTURE:
 * Anchored to clean wideband studio waveform invariance (r = 0.9995 male, r = 0.9996 female direct
 * passthrough unity) with zero static peaking or shelving tone EQs, zero delay-line pitch-comb
 * resonators, and zero white-noise sibilant generators. Reconstructs continuous vocal-tract
 * trajectories through span-proportional one-shot C1 Cubic-Hermite crest repair, 512-point
 * Root-Hann COLA noise separation (with startup-delay boot alignment, peak-preserving Rayleigh
 * floor guard, instantaneous + cooldown squelch-tail suppression, and Hop-1 peak-harmonic female
 * pinch calibration), 4th-order 82-290 Hz Linkwitz-Riley asymmetric half-wave-biased glottal
 * closure snap, and continuous 3.0-7.6 kHz vowel-to-sibilant orthogonal self-convolution.
 *
 * MEMORY & REAL-TIME CONTRACT:
 * - Zero dynamic heap allocation (no malloc, no free, no OS syscalls, no external libm).
 * - Fixed static state footprint: VX_VOICE_OEM_STATE_MAX_BYTES (24576 bytes aligned to 8 bytes;
 *   exact compiled v3.2 Rust state is 17440 bytes = 17.03 KiB static SRAM per channel).
 * - Total pipeline delay: 608 samples (96-sample one-shot C1 Hermite de-clipper + 512-sample
 *   Root-Hann 50%-overlap COLA spectral engine = 12.67 ms at 48 kHz, below echo perception).
 */

#ifndef VX_VOICE_OEM_H
#define VX_VOICE_OEM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Fixed upper-bound byte capacity for static caller allocation on bare-metal MCUs/DSPs (24 KiB). */
#define VX_VOICE_OEM_STATE_MAX_BYTES 24576U

/* Exact compiled v3.2 Rust state size on 64-bit targets (17.03 KiB; <= 17440 bytes on 32-bit MCUs). */
#define VX_VOICE_OEM_STATE_EXACT_BYTES_LP64 17440U

/* Total algorithmic pipeline delay in PCM samples (96 declip + 512 COLA = 12.67 ms at 48 kHz). */
#define VX_VOICE_OEM_TOTAL_LATENCY_SAMPLES 608U

/* Helper macro to declare an 8-byte-aligned static channel state buffer in C99/C11 firmware. */
#define VX_VOICE_OEM_DECLARE_STATIC_STATE(var_name) \
    union {                                         \
        uint64_t align8;                            \
        uint8_t bytes[VX_VOICE_OEM_STATE_MAX_BYTES];\
    } var_name

/* Factory hardware endpoint presets matching VxOemEndpointProfile in vx_voice_oem.rs. */
typedef enum VxOemEndpointProfile {
    VX_OEM_PROFILE_FULL_RANGE_LUXURY_SPEAKER    = 0, /* 45 Hz zero-phase COLA excursion guard, full glottal snap + studio air */
    VX_OEM_PROFILE_MARITIME_COMPARTMENT_SPEAKER = 1, /* 82 Hz excursion guard, self-calibrating pinch/valley clearing */
    VX_OEM_PROFILE_COMPACT_TRANSCEIVER_SPEAKER  = 2, /* 250 Hz voice-coil excursion guard + crisp sibilant stroke */
    VX_OEM_PROFILE_VOICE_LOGGING_RECORDER       = 3  /* 55 Hz zero-phase COLA excursion guard, forensic de-static & C1 crest repair */
} VxOemEndpointProfile;

/* Hardware tuning contract matching #[repr(C)] VxVoiceOemConfig in vx_voice_oem.rs (zero static EQ). */
typedef struct VxVoiceOemConfig {
    uint32_t sample_rate_hz;           /* Host I2S/PCM clock in Hz (8000 .. 96000, e.g. 48000) */
    float    driver_highpass_hz;       /* Transducer excursion boundary in Hz (35.0 .. 400.0; <= 65 Hz runs zero-phase COLA) */
    float    chest_warmth_gain;        /* 82-290 Hz asymmetric glottal snap + 115-275 Hz skirt completion (0.0 .. 1.0) */
    float    intelligibility_tilt_gain;/* 2.65-4.6 kHz upper skirt + 3.0-7.6 kHz vowel-to-sibilant self-convolution (0.0 .. 1.0) */
    float    compartment_deboom_gain;  /* Self-calibrating 255-3,150 Hz pinch relaxation & valley clearing (0.0 .. 1.0) */
    float    noise_peel_amount;        /* 512-pt Root-Hann COLA Erlang-3 minimum-statistics peel (0.0 .. 0.995) */
    uint8_t  preserve_signaling_tones; /* 1 = single-wire phase-continuous SELCAL / DTMF / chime invariance, 0 = off */
} VxVoiceOemConfig;

/* Opaque handle pointing into caller-owned VX_VOICE_OEM_DECLARE_STATIC_STATE memory. */
typedef struct VxVoiceOemState VxVoiceOemState;

/* Return exact byte size required for one channel of VxVoiceOemState (guaranteed <= 24576). */
size_t vx_voice_oem_state_size(void);

/* Populate out_config with factory-calibrated defaults for a hardware endpoint and sample clock. */
int32_t vx_voice_oem_default_config(
    VxOemEndpointProfile profile,
    uint32_t sample_rate_hz,
    VxVoiceOemConfig *out_config
);

/*
 * Initialize a caller-supplied static memory buffer as a live VxVoiceOemState channel.
 * Returns pointer to initialized state on success, or NULL if memory_bytes < vx_voice_oem_state_size()
 * or buffer alignment is not 4-byte aligned.
 */
VxVoiceOemState *vx_voice_oem_init(
    void *caller_static_memory,
    size_t memory_bytes,
    const VxVoiceOemConfig *config
);

/* Clear delay lines and spectral envelopes on channel change or push-to-talk key transitions. */
void vx_voice_oem_reset(VxVoiceOemState *state);

/*
 * Process frame_count mono normalized float32 PCM samples (-1.0f .. +1.0f) in place.
 * Safe to invoke directly inside bare-metal I2S / TDM DMA half-buffer interrupts.
 */
void vx_voice_oem_process_block(
    VxVoiceOemState *state,
    float *pcm_mono_in_place,
    size_t frame_count
);

/* Diagnostic telemetry getters for factory QA & conformance test benches. */
float vx_voice_oem_current_f0_hz(const VxVoiceOemState *state);
float vx_voice_oem_current_tone_bypass_blend(const VxVoiceOemState *state);

#ifdef __cplusplus
}
#endif

#endif /* VX_VOICE_OEM_H */
