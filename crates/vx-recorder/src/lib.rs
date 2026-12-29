#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

//! # VectraCraft & SoundCraft Unified `VXD1` Recording Engine (`vx-recorder`)
//!
//! SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Clean-room pure-Rust recording architecture engineered for direct deployment inside
//! **VectraCraft VX Studio** (`crates/vx-recorder`) and upstream-compatible adoption back
//! into **SoundCraft** (`soundcraft-playback` + `soundcraft-engine` + `soundcraft-model`),
//! aligned with **`storytold/craft-libs`** (`craft-atomic`, `craft-audio`, `craft-media`,
//! `craft-docpath`, `craft-time`, `craft-history`, and `craft-keymap`).
//!
//! ## Five SoundCraft Recording Gaps Closed While Adding Native VectraCraft `VXD1` Capture
//! 1. **Decoupled Input Monitoring, Explicit Device Selection & Dual-Clock Cushion (`Issue #42`)**:
//!    Separates `record_arm` (`R`) from `input_monitor` (`I`) behind `auto_input_monitoring`,
//!    exposes explicit `AudioDeviceDescriptor` selection rather than forcing only the host default
//!    input device, detects virtual-loopback feedback hazards (`VoiceMeeter`, `VB-Cable`,
//!    `BlackHole`, `Loopback`, `PipeWire`, `VectraCraft Virtual Bus`), and smooths dual-device
//!    crystal clock drift through a 4-point `C1` cubic-Hermite PI-servo monitor cushion.
//! 2. **Ephemeral Runtime Arm & Monitor Hygiene (`Issue #781`)**:
//!    Keeps `record_arm` and `input_monitor` inside runtime memory (`TrackRuntimeRecordState`),
//!    clearing both states on session load or autosave recovery and excluding arm/monitor toggles
//!    from the 40-entry document Undo/Redo stack.
//! 3. **Pro Tools Two-Step `RecordReady` & Non-Stopping Punch-Out (`Issues #1820 & #1265`)**:
//!    `transport.record_ready` from `Stopped` enters flashing `RecordReady` (priming the input
//!    capture stream while keeping the playhead stationary until `Play` or `Space`), `F12` /
//!    `Cmd+Space` (`transport.record`) records immediately, and punching out during playback
//!    seals the take and places the clip while leaving transport playback rolling.
//! 4. **Fault-Safe `craft-atomic` Take Finalization & Typed Error Propagation (`Issue #913`)**:
//!    Stages takes in hidden sibling `.craft_tmp` files, flushes physical storage (`sync_all`),
//!    atomically renames with bounded `200 ms` Windows lock-retry backoff, syncs the parent
//!    directory on Unix, and returns typed `Result<Vec<CompletedVxd1Take>, VxRecordError>`
//!    carrying `kept_staging_path` diagnostics instead of swallowing writer failures.
//! 5. **Seamless `MAX_IMPORT_SAMPLES` Rollover, `RF64`, Live `Peaks` & `VXD1` Smart-WAV (`Issues #888, #1403, #2229`)**:
//!    Rolls multi-hour takes cleanly at `MAX_IMPORT_SAMPLES / channels` frame boundaries with
//!    zero dropped samples, upgrades `>= 4 GiB` streams to EBU Tech 3306 `RF64` + `ds64`, builds
//!    per-channel `256`-frame min/max `Peaks` pyramids live during capture, and embeds an
//!    IEEE `CRC-32`-sealed **`VXD1` Partition-of-Unity (`65,535 == 1.0`)** ancillary RIFF chunk
//!    so every recorded `.wav` plays everywhere while opening instantaneously in VectraCraft with
//!    zero post-record FFT wait.

/// Matches `SoundCraft` `MAX_IMPORT_SAMPLES` (`1_000_000_000` total scalar samples across channels).
pub const SOUNDCRAFT_MAX_IMPORT_SAMPLES: u64 = 1_000_000_000;

/// Standard `RIFF` `32-bit` chunk size threshold (`4 GiB - 4096 bytes` safety margin) before automatic `RF64` promotion.
pub const RIFF_RF64_PROMOTION_THRESHOLD_BYTES: u64 = 0xFFFF_F000;

/// VectraCraft Smart-WAV ancillary chunk identifier (`"VXD1"`).
pub const VXD1_CHUNK_FOURCC: [u8; 4] = *b"VXD1";

/// VectraCraft `VXD1` binary payload schema revision.
pub const VXD1_FORMAT_VERSION: u16 = 1;

/// Exact unsigned 16-bit Partition-of-Unity sum invariant (`w_vocal + w_trans + w_resid == 65,535`).
pub const VXD1_UNITY_WEIGHT_U16: u16 = 65_535;

/// Streaming `50%`-overlap hop stride (`256` frames = `5.33 ms` @ `48 kHz`).
pub const VXD1_HOP_FRAMES: usize = 256;

/// Root-Hann analysis window length (`512` frames = `10.67 ms` @ `48 kHz`, `w^2[n] + w^2[n+256] == 1.0`).
pub const VXD1_WINDOW_FRAMES: usize = 512;

/// Live waveform overview bucket resolution (`256` frames per min/max pair, matching `SoundCraft` `Peaks` base tier).
pub const PEAKS_FRAMES_PER_BUCKET: usize = 256;

/// Universal `C1` Hermite de-clipper lookahead length (`128` frames = `2.67 ms` @ `48 kHz`).
pub const VX_REC_DECLIP_LOOKAHEAD_FRAMES: usize = 128;

/// Maximum undo entries retained in `craft-history`-aligned stack (`40` deterministic steps).
pub const CRAFT_HISTORY_MAX_ENTRIES: usize = 40;

// Dotted `craft-keymap` command identifiers shared across SoundCraft and VectraCraft.
pub const CMD_TRANSPORT_RECORD: &str = "transport.record";
pub const CMD_TRANSPORT_RECORD_READY: &str = "transport.record_ready";
pub const CMD_TRANSPORT_PLAY: &str = "transport.play";
pub const CMD_TRANSPORT_TOGGLE: &str = "transport.toggle";
pub const CMD_TRANSPORT_STOP: &str = "transport.stop";
pub const CMD_TRANSPORT_PUNCH_OUT: &str = "transport.punch_out";

pub(crate) static ATOMIC_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(1);
use std::sync::atomic::AtomicU64;

pub mod clock_and_ring;
pub mod session_and_wav;
pub mod transport_and_fs;
pub mod vxd1_and_hermite;

pub use clock_and_ring::*;
pub use session_and_wav::*;
pub use transport_and_fs::*;
pub use vxd1_and_hermite::*;

#[cfg(test)]
mod tests;
