/* SPDX-License-Identifier: LicenseRef-MITNC-1.0 */
/*
 * SpectraCraft DAW Plugin C-ABI Header (ABI v1)
 *
 * Companion header for `spectracraft-mono` built with `--no-default-features --features plugin-ffi`.
 * Allows VST3, AUv3, AAX, CLAP, and JUCE C/C++/Objective-C++ host wrappers to drive
 * SpectraCraft's authoritative five-stage Rust audio engine without UI dependencies.
 *
 * Protected invariants:
 * - Five-stage order: Dry -> Surgical Dry -> Optional Mic -> Optional Room -> Optional Plugin Slot.
 * - Zero original PCM blending: Stages 3-5 operate strictly on the regenerated dry signal.
 * - Independent stage bypass: Mic, Room, and Plugin Slot default OFF (bit-identical pass-through).
 * - Display isolation: zero UI/layout state is exposed in parameters or state chunks.
 */

#ifndef SPECTRACRAFT_PLUGIN_H
#define SPECTRACRAFT_PLUGIN_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define SPECTRACRAFT_PLUGIN_ABI_VERSION 1u

/* Status codes */
#define SPECTRACRAFT_OK 0
#define SPECTRACRAFT_ERR_NULL (-1)
#define SPECTRACRAFT_ERR_INVALID_ARG (-2)
#define SPECTRACRAFT_ERR_PROCESSING (-3)
#define SPECTRACRAFT_ERR_PANIC (-99)

/* Stable parameter IDs matching spectracraft_mono::plugin_host::PluginParamId */
typedef enum SpectraCraftParamId {
    SC_PARAM_SOURCE_INDEX = 0,
    SC_PARAM_CHARACTER_TARGET = 1,
    SC_PARAM_SIGNAL_PATH = 2,
    SC_PARAM_SOURCE_VARIANT = 3,
    SC_PARAM_STRAIGHTEN_MODE = 4,
    SC_PARAM_PRESERVE_BENDS = 5,
    SC_PARAM_PROFILE_GUIDANCE = 6,
    SC_PARAM_MIC_ENABLED = 7,
    SC_PARAM_MIC_CATALOG_INDEX = 8,
    SC_PARAM_PREAMP_DRIVE = 9,
    SC_PARAM_ROOM_ENABLED = 10,
    SC_PARAM_ROOM_PRESET = 11,
    SC_PARAM_PLUGIN_SLOT_ENABLED = 12,
    SC_PARAM_PLUGIN_SLOT_MODEL = 13,
    SC_PARAM_PLUGIN_EQ_LOW_DB = 14,
    SC_PARAM_PLUGIN_EQ_HIGH_DB = 15,
    SC_PARAM_PLUGIN_AMOUNT = 16,
    SC_PARAM_PLUGIN_CEILING_DBFS = 17,
    SC_PARAM_VECTOR_FULLNESS_DEPTH = 18,
    SC_PARAM_VECTOR_PLUCK_CLARITY = 19,
    SC_PARAM_VECTOR_FLOOR_CLEANLINESS = 20,
    SC_PARAM_VECTOR_SOLO_STEM = 21
} SpectraCraftParamId;

typedef struct SpectraCraftPluginHandle SpectraCraftPluginHandle;

uint32_t spectracraft_plugin_abi_version(void);
uint32_t spectracraft_plugin_param_count(void);

SpectraCraftPluginHandle *spectracraft_plugin_create(
    uint32_t sample_rate,
    uint32_t max_block_size
);

void spectracraft_plugin_destroy(SpectraCraftPluginHandle *handle);

int32_t spectracraft_plugin_prepare(
    SpectraCraftPluginHandle *handle,
    uint32_t sample_rate,
    uint32_t max_block_size
);

int32_t spectracraft_plugin_reset(SpectraCraftPluginHandle *handle);

uint32_t spectracraft_plugin_latency_samples(const SpectraCraftPluginHandle *handle);

int32_t spectracraft_plugin_get_param_normalized(
    const SpectraCraftPluginHandle *handle,
    uint32_t param_id,
    double *out_value
);

int32_t spectracraft_plugin_set_param_normalized(
    SpectraCraftPluginHandle *handle,
    uint32_t param_id,
    double normalized
);

/* Supports disjoint buffers or in-place (in_mono == out_mono); partial overlap returns SPECTRACRAFT_ERR_INVALID_ARG. */
int32_t spectracraft_plugin_process_post_dry_mono(
    const SpectraCraftPluginHandle *handle,
    const float *in_mono,
    float *out_mono,
    size_t frames
);

/* Supports disjoint buffers or zero-alloc in-place (in_mono == out_mono). */
int32_t spectracraft_plugin_process_realtime_stage5_mono(
    SpectraCraftPluginHandle *handle,
    const float *in_mono,
    float *out_mono,
    size_t frames
);

/* Stereo Stage 5 callback with linked stereo true-peak limiting; supports disjoint or paired in-place buffers. */
int32_t spectracraft_plugin_process_realtime_stage5_stereo(
    SpectraCraftPluginHandle *handle,
    const float *in_left,
    const float *in_right,
    float *out_left,
    float *out_right,
    size_t frames
);

int32_t spectracraft_plugin_export_state_json(
    const SpectraCraftPluginHandle *handle,
    uint8_t **out_ptr,
    size_t *out_len
);

void spectracraft_plugin_free_bytes(uint8_t *ptr, size_t len);

int32_t spectracraft_plugin_import_state_json(
    SpectraCraftPluginHandle *handle,
    const uint8_t *data,
    size_t len
);

/* Pre-splits dry_mono into cached Law-29 physical vector stems for CATALOG_204[prior_index]. */
int32_t spectracraft_plugin_prepare_vector_stems(
    SpectraCraftPluginHandle *handle,
    const float *dry_mono,
    size_t frames,
    uint32_t prior_index
);

/* Zero-alloc audio-thread Law-29 vector stem block mixer reading live params 18..=21 atomically. */
int32_t spectracraft_plugin_mix_vector_stems_mono(
    const SpectraCraftPluginHandle *handle,
    size_t start_frame,
    float *out_mono,
    size_t frames
);

#ifdef __cplusplus
}
#endif

#endif /* SPECTRACRAFT_PLUGIN_H */
