// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Stable C-ABI symbols for VST3/AUv3/AAX/CLAP/JUCE native C/C++ plugin bridges.
//! Matching header: `include/vectracraft_plugin.h`.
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
pub struct VectraCraftPluginHandle {
    inner: DawPluginHost,
}

#[no_mangle]
pub extern "C" fn vectracraft_plugin_abi_version() -> u32 {
    PLUGIN_ABI_VERSION
}

#[no_mangle]
pub extern "C" fn vectracraft_plugin_param_count() -> u32 {
    PLUGIN_PARAMS.len() as u32
}

#[no_mangle]
pub extern "C" fn vectracraft_plugin_create(
    sample_rate: u32,
    max_block_size: u32,
) -> *mut VectraCraftPluginHandle {
    match catch_unwind(|| {
        DawPluginHost::new(sample_rate, max_block_size as usize)
            .ok()
            .map(|inner| Box::into_raw(Box::new(VectraCraftPluginHandle { inner })))
            .unwrap_or(std::ptr::null_mut())
    }) {
        Ok(ptr) => ptr,
        Err(_) => std::ptr::null_mut(),
    }
}

/// # Safety
/// `handle` must be null or a pointer previously returned by `vectracraft_plugin_create`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_destroy(handle: *mut VectraCraftPluginHandle) {
    if handle.is_null() || !handle.is_aligned() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        drop(Box::from_raw(handle));
    }));
}

/// # Safety
/// `handle` must be a valid pointer returned by `vectracraft_plugin_create`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_prepare(
    handle: *mut VectraCraftPluginHandle,
    sample_rate: u32,
    max_block_size: u32,
) -> i32 {
    if handle.is_null() {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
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
/// `handle` must be a valid pointer returned by `vectracraft_plugin_create`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_reset(handle: *mut VectraCraftPluginHandle) -> i32 {
    if handle.is_null() {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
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
/// `handle` must be a valid pointer returned by `vectracraft_plugin_create`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_latency_samples(
    handle: *const VectraCraftPluginHandle,
) -> u32 {
    if handle.is_null() || !handle.is_aligned() {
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
pub unsafe extern "C" fn vectracraft_plugin_get_param_normalized(
    handle: *const VectraCraftPluginHandle,
    param_id: u32,
    out_value: *mut f64,
) -> i32 {
    if handle.is_null() || out_value.is_null() {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() || !out_value.is_aligned() {
        return SC_ERR_INVALID_ARG;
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
/// `handle` must be a valid pointer returned by `vectracraft_plugin_create`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_set_param_normalized(
    handle: *mut VectraCraftPluginHandle,
    param_id: u32,
    normalized: f64,
) -> i32 {
    if handle.is_null() {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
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
pub unsafe extern "C" fn vectracraft_plugin_process_post_dry_mono(
    handle: *const VectraCraftPluginHandle,
    in_mono: *const f32,
    out_mono: *mut f32,
    frames: usize,
) -> i32 {
    if handle.is_null() || (frames > 0 && (in_mono.is_null() || out_mono.is_null())) {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
    }
    if frames == 0 {
        return SC_OK;
    }
    if frames > MAX_FFI_F32_FRAMES || !in_mono.is_aligned() || !out_mono.is_aligned() {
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
pub unsafe extern "C" fn vectracraft_plugin_process_realtime_stage5_mono(
    handle: *mut VectraCraftPluginHandle,
    in_mono: *const f32,
    out_mono: *mut f32,
    frames: usize,
) -> i32 {
    if handle.is_null() || (frames > 0 && (in_mono.is_null() || out_mono.is_null())) {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
    }
    if frames == 0 {
        return SC_OK;
    }
    if frames > MAX_FFI_F32_FRAMES || !in_mono.is_aligned() || !out_mono.is_aligned() {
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
pub unsafe extern "C" fn vectracraft_plugin_process_realtime_stage5_stereo(
    handle: *mut VectraCraftPluginHandle,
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
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
    }
    if frames == 0 {
        return SC_OK;
    }
    if frames > MAX_FFI_F32_FRAMES
        || !in_left.is_aligned()
        || !in_right.is_aligned()
        || !out_left.is_aligned()
        || !out_right.is_aligned()
    {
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
/// with `vectracraft_plugin_free_bytes(*out_ptr, *out_len)`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_export_state_json(
    handle: *const VectraCraftPluginHandle,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    if handle.is_null() || out_ptr.is_null() || out_len.is_null() {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() || !out_ptr.is_aligned() || !out_len.is_aligned() {
        return SC_ERR_INVALID_ARG;
    }
    *out_ptr = std::ptr::null_mut();
    *out_len = 0;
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
/// `ptr` and `len` must match values returned by `vectracraft_plugin_export_state_json`.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_free_bytes(ptr: *mut u8, len: usize) {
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
pub unsafe extern "C" fn vectracraft_plugin_import_state_json(
    handle: *mut VectraCraftPluginHandle,
    data: *const u8,
    len: usize,
) -> i32 {
    if handle.is_null() || (len > 0 && data.is_null()) {
        return SC_ERR_NULL;
    }
    const MAX_STATE_JSON_BYTES: usize = 2 * 1024 * 1024;
    if !handle.is_aligned() || len > MAX_STATE_JSON_BYTES {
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

/// Pre-split `dry_mono` (`frames` samples) into cached Law-29 vector stems for `prior_index` (`0..204`).
///
/// # Safety
/// `handle` and `dry_mono` must be non-null and valid for `frames` `f32` samples.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_prepare_vector_stems(
    handle: *mut VectraCraftPluginHandle,
    dry_mono: *const f32,
    frames: usize,
    prior_index: u32,
) -> i32 {
    if handle.is_null() || (frames > 0 && dry_mono.is_null()) {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() || frames == 0 || frames > MAX_FFI_F32_FRAMES || !dry_mono.is_aligned()
    {
        return SC_ERR_INVALID_ARG;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let slice = std::slice::from_raw_parts(dry_mono, frames);
        match (&mut *handle)
            .inner
            .prepare_vector_stems_from_dry(slice, prior_index as usize)
        {
            Ok(()) => SC_OK,
            Err(_) => SC_ERR_INVALID_ARG,
        }
    })) {
        Ok(code) => code,
        Err(_) => SC_ERR_PANIC,
    }
}

/// Zero-allocation audio-thread Law-29 vector stem block mixer reading live parameters `18..=21`
/// from the lock-free `AtomicRealtimeSliderBus`.
///
/// # Safety
/// `handle` and `out_mono` must be non-null and valid for `frames` `f32` samples.
#[no_mangle]
pub unsafe extern "C" fn vectracraft_plugin_mix_vector_stems_mono(
    handle: *const VectraCraftPluginHandle,
    start_frame: usize,
    out_mono: *mut f32,
    frames: usize,
) -> i32 {
    if handle.is_null() || (frames > 0 && out_mono.is_null()) {
        return SC_ERR_NULL;
    }
    if !handle.is_aligned() {
        return SC_ERR_INVALID_ARG;
    }
    if frames == 0 {
        return SC_OK;
    }
    if frames > MAX_FFI_F32_FRAMES || !out_mono.is_aligned() {
        return SC_ERR_INVALID_ARG;
    }
    match catch_unwind(AssertUnwindSafe(|| {
        let out_slice = std::slice::from_raw_parts_mut(out_mono, frames);
        match (&*handle)
            .inner
            .mix_realtime_vector_stems_block(start_frame, out_slice)
        {
            Ok(()) => SC_OK,
            Err(_) => SC_ERR_PROCESSING,
        }
    })) {
        Ok(code) => code,
        Err(_) => SC_ERR_PANIC,
    }
}
