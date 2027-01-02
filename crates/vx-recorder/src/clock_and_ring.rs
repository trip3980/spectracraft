// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Sample ranges, deterministic take naming, IEEE 802.3 CRC-32, `#42` virtual-loopback hazard
//! detector, dual-clock `C1` Hermite drift cushion, and `#2229` lock-free SPSC capture ring.

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

// ============================================================================
// 1. `craft-time`, `craft-docpath`, and `craft-media` Compatible Primitives
// ============================================================================

/// Sample-accurate half-open timeline interval `[start, end)` aligned with `craft-time` / `soundcraft-time::Range`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleRange {
    pub start: u64,
    pub end: u64,
}

impl SampleRange {
    pub const MAX_POSITION: u64 = i64::MAX as u64;

    pub fn new(start: u64, end: u64) -> Option<Self> {
        if start <= end && end <= Self::MAX_POSITION {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub const fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub const fn is_empty(&self) -> bool {
        self.end <= self.start
    }

    pub const fn contains(&self, sample_pos: u64) -> bool {
        sample_pos >= self.start && sample_pos < self.end
    }
}

/// Sanitizes user track names into safe local take stems following `craft-docpath` rules:
/// strips path separators, control bytes, traversal tokens, and Windows reserved device names.
pub fn sanitize_take_stem(track_name: &str, take_number: u32, segment_index: u32) -> String {
    let mut cleaned = String::with_capacity(track_name.len().min(48));
    let mut prev_underscore = false;
    for ch in track_name.chars() {
        let allowed = ch.is_ascii_alphanumeric() || ch == '-' || ch == '_';
        if allowed {
            cleaned.push(ch);
            prev_underscore = false;
        } else if !prev_underscore && !cleaned.is_empty() {
            cleaned.push('_');
            prev_underscore = true;
        }
        if cleaned.len() >= 48 {
            break;
        }
    }
    while cleaned.ends_with('_') || cleaned.ends_with('.') || cleaned.ends_with(' ') {
        cleaned.pop();
    }
    if cleaned.is_empty() || is_windows_reserved_device_stem(&cleaned) {
        cleaned = String::from("AudioTrack");
    }
    if segment_index == 0 {
        format!("{cleaned}_Take_{take_number:03}")
    } else {
        let part = segment_index.saturating_add(1);
        format!("{cleaned}_Take_{take_number:03}_Part_{part:02}")
    }
}

pub(crate) fn is_windows_reserved_device_stem(candidate: &str) -> bool {
    let upper = candidate.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Bit-exact IEEE 802.3 `CRC-32` (`0xEDB8_8320`) matching `craft-media::crc32`.
pub fn ieee_crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

// ============================================================================
// 2. Typed Errors (Zero Swallowed Writer Panics — `SoundCraft` Issue #913 Fix)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VxRecordError {
    InvalidChannelCount(u16),
    InvalidSampleRate(u32),
    InvalidTimelineRange {
        start: u64,
        end: u64,
    },
    NoArmedTracks,
    TakeCommitFailed {
        target_path: PathBuf,
        kept_staging_path: Option<PathBuf>,
        reason: String,
    },
    DirectorySyncWarning {
        committed_path: PathBuf,
        reason: String,
    },
    MalformedWavContainer(String),
    MissingVxd1Chunk,
    Vxd1CrcMismatch {
        expected: u32,
        actual: u32,
    },
    Vxd1UnityInvariantViolation {
        hop_index: usize,
        sum_u32: u32,
    },
}

impl fmt::Display for VxRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelCount(ch) => write!(f, "unsupported audio channel count: {ch}"),
            Self::InvalidSampleRate(sr) => write!(f, "unsupported audio sample rate: {sr} Hz"),
            Self::InvalidTimelineRange { start, end } => {
                write!(f, "invalid sample timeline range [{start}, {end})")
            }
            Self::NoArmedTracks => {
                write!(
                    f,
                    "arm at least one audio track before starting recording or Record Ready"
                )
            }
            Self::TakeCommitFailed {
                target_path,
                kept_staging_path,
                reason,
            } => match kept_staging_path {
                Some(staging) => write!(
                    f,
                    "failed to commit recorded take '{}' (recoverable staging file kept at '{}'): {reason}",
                    target_path.display(),
                    staging.display()
                ),
                None => write!(
                    f,
                    "failed to commit recorded take '{}': {reason}",
                    target_path.display()
                ),
            },
            Self::DirectorySyncWarning {
                committed_path,
                reason,
            } => write!(
                f,
                "take '{}' was renamed into place, though parent directory sync reported: {reason}",
                committed_path.display()
            ),
            Self::MalformedWavContainer(msg) => write!(f, "malformed WAV/RF64 container: {msg}"),
            Self::MissingVxd1Chunk => write!(f, "WAV container carries no VXD1 Smart-WAV chunk"),
            Self::Vxd1CrcMismatch { expected, actual } => write!(
                f,
                "VXD1 IEEE CRC-32 mismatch (expected 0x{expected:08X}, computed 0x{actual:08X})"
            ),
            Self::Vxd1UnityInvariantViolation { hop_index, sum_u32 } => write!(
                f,
                "VXD1 Partition-of-Unity sum failed at hop {hop_index}: {sum_u32} != 65535"
            ),
        }
    }
}

impl std::error::Error for VxRecordError {}

// ============================================================================
// 3. Device Selection, Ephemeral Arm/Monitor & Feedback/Drift Guards (#42, #781)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioEndpointDirection {
    Input,
    Output,
}

/// Cross-platform `cpal`-enumerated endpoint descriptor supporting explicit Input & Output selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDeviceDescriptor {
    pub device_id: String,
    pub display_name: String,
    pub direction: AudioEndpointDirection,
    pub channels: u16,
    pub sample_rate: u32,
    pub is_default: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VirtualAudioFamily {
    VoiceMeeterOrVbAudio,
    BlackHole,
    Soundflower,
    RogueAmoebaLoopback,
    PipeWireMonitor,
    VectraCraftVirtualBus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopbackHazardWarning {
    pub family: VirtualAudioFamily,
    pub input_device_name: String,
    pub output_device_name: String,
    pub recommendation: String,
}

pub(crate) fn classify_virtual_audio_family(device_name: &str) -> Option<VirtualAudioFamily> {
    let lower = device_name.to_ascii_lowercase();
    if lower.contains("voicemeeter")
        || lower.contains("vb-audio")
        || lower.contains("cable input")
        || lower.contains("cable output")
    {
        Some(VirtualAudioFamily::VoiceMeeterOrVbAudio)
    } else if lower.contains("blackhole") {
        Some(VirtualAudioFamily::BlackHole)
    } else if lower.contains("soundflower") {
        Some(VirtualAudioFamily::Soundflower)
    } else if lower.contains("loopback audio") || lower.contains("rogue amoeba") {
        Some(VirtualAudioFamily::RogueAmoebaLoopback)
    } else if lower.contains("monitor of ") || lower.contains("pipewire-loopback") {
        Some(VirtualAudioFamily::PipeWireMonitor)
    } else if lower.contains("vectracraft") {
        Some(VirtualAudioFamily::VectraCraftVirtualBus)
    } else {
        None
    }
}

/// Detects virtual-cable feedback loops (such as `VoiceMeeter Output` -> DAW Monitor -> `CABLE Input`)
/// before live monitoring closes an oscillating comb-filter loop (`SoundCraft` Issue `#42`).
pub fn detect_virtual_loopback_hazard(
    input_device: &AudioDeviceDescriptor,
    output_device: &AudioDeviceDescriptor,
) -> Option<LoopbackHazardWarning> {
    let in_family = classify_virtual_audio_family(&input_device.display_name)?;
    let out_family = classify_virtual_audio_family(&output_device.display_name)?;
    if in_family == out_family {
        Some(LoopbackHazardWarning {
            family: in_family,
            input_device_name: input_device.display_name.clone(),
            output_device_name: output_device.display_name.clone(),
            recommendation: String::from(
                "Virtual loopback endpoints share one routing family; auto-monitoring while armed is muted unless explicit Track Input Monitor (I) is enabled.",
            ),
        })
    } else {
        None
    }
}

/// Ephemeral runtime-only arm and monitor flags (`SoundCraft` Issue `#781` compliant:
/// never serialized to `.scraft` / `.vxproj` files and never recorded as document Undo mutations).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackRuntimeRecordState {
    pub track_id: u64,
    pub track_name: String,
    pub record_arm: bool,
    pub input_monitor: bool,
    pub input_channel_offset: u16,
    pub channel_count: u16,
}

impl TrackRuntimeRecordState {
    pub fn new(track_id: u64, track_name: impl Into<String>, channel_count: u16) -> Self {
        Self {
            track_id,
            track_name: track_name.into(),
            record_arm: false,
            input_monitor: false,
            input_channel_offset: 0,
            channel_count: channel_count.max(1),
        }
    }

    /// Enforces `SoundCraft` `#781`: opening a session or recovering an autosave resets both flags.
    pub fn reset_ephemeral_on_session_open(&mut self) {
        self.record_arm = false;
        self.input_monitor = false;
    }
}

/// Decides whether live input passes to the playback monitor bus (`SoundCraft` Issue `#42` fix):
/// - Explicit `input_monitor` (`I` button) always monitors that track.
/// - Otherwise `record_arm` (`R` button) monitors solely when `auto_input_monitoring` is enabled
///   AND no same-family virtual-loopback hazard is active.
#[inline]
pub const fn should_monitor_track(
    track: &TrackRuntimeRecordState,
    auto_input_monitoring: bool,
    virtual_loopback_hazard_active: bool,
) -> bool {
    if track.input_monitor {
        true
    } else {
        auto_input_monitoring && track.record_arm && !virtual_loopback_hazard_active
    }
}

/// Dual-clock stereo/multi-channel monitor jitter cushion with PI-controlled 4-point `C1`
/// cubic-Hermite fractional interpolation. Prevents audible monitor clicks when the input ADC
/// and output DAC run on separate hardware crystals (`SoundCraft` Issue `#42`) while leaving
/// recorded disk audio untouched on the native input clock.
#[derive(Clone, Debug)]
pub struct ClockDriftMonitorCushion {
    pub(crate) channels: usize,
    pub(crate) capacity_frames: usize,
    pub(crate) target_fill_frames: usize,
    pub(crate) ring: Vec<f32>,
    pub(crate) write_frame: usize,
    pub(crate) read_frame_base: usize,
    pub(crate) available_frames: usize,
    pub(crate) frac_pos: f64,
    pub(crate) integral_err: f64,
    pub(crate) last_ratio: f64,
    pub(crate) primed: bool,
    pub(crate) has_lookbehind: bool,
}

impl ClockDriftMonitorCushion {
    pub fn new(channels: usize, target_fill_frames: usize) -> Self {
        let ch = channels.clamp(1, 64);
        let target = target_fill_frames.clamp(128, 8192);
        let cap = (target * 4).next_power_of_two();
        let ring_slots = cap.saturating_mul(ch);
        Self {
            channels: ch,
            capacity_frames: cap,
            target_fill_frames: target,
            ring: vec![0.0; ring_slots],
            write_frame: 0,
            read_frame_base: 0,
            available_frames: 0,
            frac_pos: 0.0,
            integral_err: 0.0,
            last_ratio: 1.0,
            primed: false,
            has_lookbehind: false,
        }
    }

    pub const fn current_resample_ratio(&self) -> f64 {
        self.last_ratio
    }

    pub const fn available_frames(&self) -> usize {
        self.available_frames
    }

    pub fn push_input_interleaved(&mut self, samples: &[f32]) {
        let frames = samples.len() / self.channels;
        for f in 0..frames {
            if self.available_frames >= self.capacity_frames - 4 {
                self.read_frame_base = (self.read_frame_base + 1) % self.capacity_frames;
                self.available_frames -= 1;
                self.has_lookbehind = true;
            }
            let dst_base = self.write_frame * self.channels;
            let src_base = f * self.channels;
            for c in 0..self.channels {
                let raw = samples[src_base + c];
                self.ring[dst_base + c] = if !raw.is_finite() || raw.abs() < 1.0e-15 {
                    0.0
                } else {
                    raw.clamp(-16.0, 16.0)
                };
            }
            self.write_frame = (self.write_frame + 1) % self.capacity_frames;
            self.available_frames += 1;
        }
        if !self.primed && self.available_frames >= self.target_fill_frames {
            self.primed = true;
        }
    }

    pub fn pull_monitor_interleaved(&mut self, out: &mut [f32]) {
        let out_frames = out.len() / self.channels;
        if !self.primed || self.available_frames < 6 {
            out.fill(0.0);
            return;
        }
        let fill_err = (self.available_frames as f64 - self.target_fill_frames as f64)
            / (self.target_fill_frames as f64);
        self.integral_err = (self.integral_err + fill_err * 0.0005).clamp(-0.004, 0.004);
        let ratio = (1.0 + 0.0025 * fill_err + self.integral_err).clamp(0.995, 1.005);
        self.last_ratio = ratio;

        for f in 0..out_frames {
            if self.available_frames < 5 {
                out[f * self.channels..].fill(0.0);
                self.primed = false;
                self.frac_pos = 0.0;
                break;
            }
            let mu = self.frac_pos.clamp(0.0, 1.0);
            let idx_0 = self.read_frame_base;
            let idx_m1 = if self.has_lookbehind {
                (self.read_frame_base + self.capacity_frames - 1) % self.capacity_frames
            } else {
                idx_0
            };
            let idx_1 = (self.read_frame_base + 1) % self.capacity_frames;
            let idx_2 = (self.read_frame_base + 2) % self.capacity_frames;

            let dst_base = f * self.channels;
            for c in 0..self.channels {
                let xm1 = f64::from(self.ring[idx_m1 * self.channels + c]);
                let x0 = f64::from(self.ring[idx_0 * self.channels + c]);
                let x1 = f64::from(self.ring[idx_1 * self.channels + c]);
                let x2 = f64::from(self.ring[idx_2 * self.channels + c]);
                let c1 = 0.5 * (x1 - xm1);
                let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
                let c3 = 1.5 * (x0 - x1) + 0.5 * (x2 - xm1);
                let y = ((c3 * mu + c2) * mu + c1) * mu + x0;
                out[dst_base + c] = if !y.is_finite() || y.abs() < 1.0e-15 {
                    0.0
                } else {
                    y.clamp(-16.0, 16.0) as f32
                };
            }

            self.frac_pos += ratio;
            while self.frac_pos >= 1.0 && self.available_frames > 4 {
                self.frac_pos -= 1.0;
                self.read_frame_base = (self.read_frame_base + 1) % self.capacity_frames;
                self.available_frames -= 1;
                self.has_lookbehind = true;
            }
            if self.frac_pos >= 1.0 {
                self.read_frame_base = (self.read_frame_base + 1) % self.capacity_frames;
                self.available_frames = self.available_frames.saturating_sub(1);
                self.has_lookbehind = true;
                self.frac_pos = 0.0;
                self.primed = false;
            }
        }
    }
}

// ============================================================================
// 4. Lock-Free Zero-Allocation SPSC Real-Time Audio Capture Ring
// ============================================================================

pub(crate) struct SpscSharedRing {
    pub(crate) slots: Box<[AtomicU32]>,
    pub(crate) slot_capacity: usize,
    pub(crate) channels: usize,
    pub(crate) write_pos: AtomicUsize,
    pub(crate) read_pos: AtomicUsize,
    pub(crate) overrun_frames: AtomicU64,
    pub(crate) first_rt_warning_code: AtomicU32,
    pub(crate) stream_closed: AtomicBool,
}

/// Real-time `cpal` audio-callback producer: zero heap allocations, zero mutexes, zero panics.
pub struct VxAudioCallbackProducer {
    pub(crate) shared: Arc<SpscSharedRing>,
}

/// Background take-writer thread consumer draining captured frames to `VXD1` Smart-WAV files.
pub struct VxTakeWriterConsumer {
    pub(crate) shared: Arc<SpscSharedRing>,
}

pub const RT_WARN_NONE: u32 = 0;
pub const RT_WARN_RING_OVERRUN: u32 = 1;

/// Allocates a lock-free single-producer / single-consumer audio capture ring once at stream open.
pub fn create_spsc_capture_ring(
    capacity_frames: usize,
    channels: u16,
) -> Result<(VxAudioCallbackProducer, VxTakeWriterConsumer), VxRecordError> {
    if channels == 0 || channels > 64 {
        return Err(VxRecordError::InvalidChannelCount(channels));
    }
    let ch = usize::from(channels);
    // Extra sentinel frame keeps full vs. empty ring states unambiguous without modulo wrap ambiguity.
    const MAX_RING_FRAMES: usize = 2_097_152;
    let usable_frames = capacity_frames.clamp(256, MAX_RING_FRAMES);
    let slot_capacity = usable_frames
        .checked_add(1)
        .and_then(|frames| frames.checked_mul(ch))
        .ok_or(VxRecordError::InvalidChannelCount(channels))?;
    let mut vec_slots = Vec::with_capacity(slot_capacity);
    for _ in 0..slot_capacity {
        vec_slots.push(AtomicU32::new(0));
    }
    let shared = Arc::new(SpscSharedRing {
        slots: vec_slots.into_boxed_slice(),
        slot_capacity,
        channels: ch,
        write_pos: AtomicUsize::new(0),
        read_pos: AtomicUsize::new(0),
        overrun_frames: AtomicU64::new(0),
        first_rt_warning_code: AtomicU32::new(RT_WARN_NONE),
        stream_closed: AtomicBool::new(false),
    });
    Ok((
        VxAudioCallbackProducer {
            shared: Arc::clone(&shared),
        },
        VxTakeWriterConsumer { shared },
    ))
}

impl VxAudioCallbackProducer {
    /// Pushes interleaved `f32` frames from the real-time hardware callback without blocking or allocating.
    /// Returns the number of complete multi-channel frames enqueued.
    #[inline]
    pub fn push_interleaved_rt(&mut self, interleaved: &[f32]) -> usize {
        let ch = self.shared.channels;
        let total_frames = interleaved.len() / ch;
        if total_frames == 0 {
            return 0;
        }
        let cap = self.shared.slot_capacity;
        let mut w = self.shared.write_pos.load(Ordering::Relaxed);
        let r = self.shared.read_pos.load(Ordering::Acquire);

        let used_slots = if w >= r { w - r } else { cap - (r - w) };
        let free_slots = cap.saturating_sub(used_slots + ch);
        let writable_frames = (free_slots / ch).min(total_frames);

        for f in 0..writable_frames {
            let src_base = f * ch;
            for c in 0..ch {
                let bits = interleaved[src_base + c].to_bits();
                self.shared.slots[w].store(bits, Ordering::Relaxed);
                w += 1;
                if w == cap {
                    w = 0;
                }
            }
        }
        self.shared.write_pos.store(w, Ordering::Release);

        let dropped = total_frames - writable_frames;
        if dropped > 0 {
            self.shared
                .overrun_frames
                .fetch_add(dropped as u64, Ordering::Relaxed);
            let _ = self.shared.first_rt_warning_code.compare_exchange(
                RT_WARN_NONE,
                RT_WARN_RING_OVERRUN,
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
        }
        writable_frames
    }

    pub fn mark_stream_closed(&self) {
        self.shared.stream_closed.store(true, Ordering::Release);
    }
}

impl VxTakeWriterConsumer {
    pub fn channels(&self) -> u16 {
        self.shared.channels as u16
    }

    pub fn available_frames(&self) -> usize {
        let cap = self.shared.slot_capacity;
        let w = self.shared.write_pos.load(Ordering::Acquire);
        let r = self.shared.read_pos.load(Ordering::Relaxed);
        let used_slots = if w >= r { w - r } else { cap - (r - w) };
        used_slots / self.shared.channels
    }

    /// Drains complete interleaved frames into `dst`, returning the number of frames read.
    pub fn pop_interleaved(&mut self, dst: &mut [f32]) -> usize {
        let ch = self.shared.channels;
        let max_frames = dst.len() / ch;
        if max_frames == 0 {
            return 0;
        }
        let cap = self.shared.slot_capacity;
        let w = self.shared.write_pos.load(Ordering::Acquire);
        let mut r = self.shared.read_pos.load(Ordering::Relaxed);

        let used_slots = if w >= r { w - r } else { cap - (r - w) };
        let readable_frames = (used_slots / ch).min(max_frames);

        for f in 0..readable_frames {
            let dst_base = f * ch;
            for c in 0..ch {
                let bits = self.shared.slots[r].load(Ordering::Relaxed);
                dst[dst_base + c] = f32::from_bits(bits);
                r += 1;
                if r == cap {
                    r = 0;
                }
            }
        }
        self.shared.read_pos.store(r, Ordering::Release);
        readable_frames
    }

    pub fn overrun_frames(&self) -> u64 {
        self.shared.overrun_frames.load(Ordering::Relaxed)
    }

    pub fn first_rt_warning_code(&self) -> u32 {
        self.shared.first_rt_warning_code.load(Ordering::Relaxed)
    }

    pub fn is_stream_closed(&self) -> bool {
        self.shared.stream_closed.load(Ordering::Acquire)
    }
}
