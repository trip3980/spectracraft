// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Transport state machine (`#1820` `RecordReady`, `#1265` non-stopping live punch-out,
//! `#781` integer sample-count clock) and `#913` atomic temp-file/WAL filesystem journal.

use crate::clock_and_ring::*;
use crate::*;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, SystemTime};

// ============================================================================
// 5. Pro Tools & SoundCraft Transport State Machine (#1820 & #1265 Fixes)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordTransportPhase {
    Stopped,
    /// Record button flashes while stopped; input stream is primed and Play/Space begins the take.
    RecordReady,
    Playing,
    Recording {
        take_start_frame: u64,
        punch_range: Option<SampleRange>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportStatusSnapshot {
    pub phase: RecordTransportPhase,
    pub playhead_frame: u64,
    pub is_playing: bool,
    pub is_recording: bool,
    pub record_ready: bool,
    pub status_hint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportTransitionEffect {
    NoOpWithHint(String),
    PrimeInputStreamRecordReady,
    CancelRecordReady,
    BeginPlaybackOnly {
        start_frame: u64,
    },
    BeginRecordingPass {
        start_frame: u64,
        punch_range: Option<SampleRange>,
    },
    /// Fixes `SoundCraft` Issue `#1265`: seals take and places clip WITHOUT halting playback!
    SealTakeAndKeepPlaying {
        captured_range: SampleRange,
    },
    SealTakeAndStop {
        captured_range: SampleRange,
    },
    StopPlaybackOnly,
}

/// Deterministic transport controller reconciling Pro Tools `RecordReady` (`#1820`),
/// `F12` / `Cmd+Space` immediate recording, and non-stopping live punch-out (`#1265`).
#[derive(Clone, Debug)]
pub struct TransportRecordController {
    pub(crate) phase: RecordTransportPhase,
    pub(crate) playhead_frame: u64,
    pub(crate) selection_start_frame: u64,
    pub(crate) pre_roll_frames: u64,
    pub(crate) configured_punch_range: Option<SampleRange>,
    pub(crate) armed_for_punch_record: bool,
    pub(crate) last_hint: Option<String>,
}

impl Default for TransportRecordController {
    fn default() -> Self {
        Self::new()
    }
}

impl TransportRecordController {
    pub const fn new() -> Self {
        Self {
            phase: RecordTransportPhase::Stopped,
            playhead_frame: 0,
            selection_start_frame: 0,
            pre_roll_frames: 0,
            configured_punch_range: None,
            armed_for_punch_record: false,
            last_hint: None,
        }
    }

    pub fn set_selection_and_preroll(
        &mut self,
        selection_start_frame: u64,
        pre_roll_frames: u64,
        punch_range: Option<SampleRange>,
    ) {
        self.selection_start_frame = selection_start_frame;
        self.pre_roll_frames = pre_roll_frames;
        self.configured_punch_range = punch_range;
        if matches!(
            self.phase,
            RecordTransportPhase::Stopped | RecordTransportPhase::RecordReady
        ) {
            self.playhead_frame = selection_start_frame.saturating_sub(pre_roll_frames);
        }
    }

    pub fn advance_audio_clock(&mut self, frames: u64) -> Option<TransportTransitionEffect> {
        match self.phase {
            RecordTransportPhase::Stopped | RecordTransportPhase::RecordReady => None,
            RecordTransportPhase::Playing => {
                let prev = self.playhead_frame;
                self.playhead_frame = self.playhead_frame.saturating_add(frames);
                if self.armed_for_punch_record {
                    if let Some(punch) = self.configured_punch_range {
                        if prev < punch.start && self.playhead_frame >= punch.start {
                            self.armed_for_punch_record = false;
                            self.phase = RecordTransportPhase::Recording {
                                take_start_frame: punch.start,
                                punch_range: Some(punch),
                            };
                            return Some(TransportTransitionEffect::BeginRecordingPass {
                                start_frame: punch.start,
                                punch_range: Some(punch),
                            });
                        }
                    }
                }
                None
            }
            RecordTransportPhase::Recording {
                take_start_frame,
                punch_range,
            } => {
                self.playhead_frame = self.playhead_frame.saturating_add(frames);
                if let Some(punch) = punch_range {
                    if self.playhead_frame >= punch.end {
                        // Automatic punch-out at `punch.end` keeps playback rolling (`#1265`)!
                        self.configured_punch_range = None;
                        self.armed_for_punch_record = false;
                        self.phase = RecordTransportPhase::Playing;
                        let end_pos = punch.end.max(take_start_frame);
                        let captured_range = SampleRange {
                            start: take_start_frame,
                            end: end_pos,
                        };
                        return Some(TransportTransitionEffect::SealTakeAndKeepPlaying {
                            captured_range,
                        });
                    }
                }
                None
            }
        }
    }

    pub fn snapshot(&self) -> TransportStatusSnapshot {
        let is_recording = matches!(self.phase, RecordTransportPhase::Recording { .. });
        let is_playing = matches!(
            self.phase,
            RecordTransportPhase::Playing | RecordTransportPhase::Recording { .. }
        );
        let record_ready = self.phase == RecordTransportPhase::RecordReady;
        TransportStatusSnapshot {
            phase: self.phase,
            playhead_frame: self.playhead_frame,
            is_playing,
            is_recording,
            record_ready,
            status_hint: self.last_hint.clone(),
        }
    }

    /// Dispatches a `craft-keymap` transport command (`transport.record_ready`, `transport.record`,
    /// `transport.play`, `transport.toggle`, `transport.punch_out`, `transport.stop`).
    pub fn dispatch_command(
        &mut self,
        command_id: &str,
        any_track_armed: bool,
    ) -> TransportTransitionEffect {
        match command_id {
            // Toolbar / Transport Window Record button (`#1820`):
            // - From `Stopped` -> enters flashing `RecordReady` without moving transport.
            // - From `RecordReady` -> leaves `RecordReady` cleanly without recording.
            // - From `Playing` -> live punch-in at current playhead.
            // - From `Recording` -> live punch-out (`finish_recording_keep_playing`, `#1265`).
            CMD_TRANSPORT_RECORD_READY => match self.phase {
                RecordTransportPhase::Stopped => {
                    if !any_track_armed {
                        let msg = String::from(
                            "No audio track is record-enabled (R); arm a track first.",
                        );
                        self.last_hint = Some(msg.clone());
                        TransportTransitionEffect::NoOpWithHint(msg)
                    } else {
                        self.phase = RecordTransportPhase::RecordReady;
                        self.last_hint = Some(String::from(
                            "Record Ready: press Play or Space to start recording.",
                        ));
                        TransportTransitionEffect::PrimeInputStreamRecordReady
                    }
                }
                RecordTransportPhase::RecordReady => {
                    self.phase = RecordTransportPhase::Stopped;
                    self.armed_for_punch_record = false;
                    self.last_hint = None;
                    TransportTransitionEffect::CancelRecordReady
                }
                RecordTransportPhase::Playing => self.punch_in_at_playhead(any_track_armed),
                RecordTransportPhase::Recording {
                    take_start_frame, ..
                } => self.finish_recording_keep_playing(take_start_frame),
            },

            // `F12` or `Cmd+Space` / `Ctrl+Space`: immediate one-key record from stop,
            // or live punch-in / non-stopping punch-out while rolling (`#1820` + `#1265`).
            CMD_TRANSPORT_RECORD => match self.phase {
                RecordTransportPhase::Stopped | RecordTransportPhase::RecordReady => {
                    if !any_track_armed {
                        self.armed_for_punch_record = false;
                        let msg = String::from(
                            "No audio track is record-enabled (R); arm a track first.",
                        );
                        self.last_hint = Some(msg.clone());
                        TransportTransitionEffect::NoOpWithHint(msg)
                    } else {
                        let start = self
                            .selection_start_frame
                            .saturating_sub(self.pre_roll_frames);
                        self.playhead_frame = start;
                        let take_start = self
                            .configured_punch_range
                            .map_or(self.selection_start_frame, |p| p.start);
                        if start < take_start {
                            self.configured_punch_range = Some(SampleRange {
                                start: take_start,
                                end: self
                                    .configured_punch_range
                                    .map_or(SampleRange::MAX_POSITION, |p| p.end),
                            });
                            self.armed_for_punch_record = true;
                            self.phase = RecordTransportPhase::Playing;
                            self.last_hint = None;
                            TransportTransitionEffect::BeginPlaybackOnly { start_frame: start }
                        } else {
                            self.armed_for_punch_record = false;
                            self.phase = RecordTransportPhase::Recording {
                                take_start_frame: start,
                                punch_range: self.configured_punch_range,
                            };
                            self.last_hint = None;
                            TransportTransitionEffect::BeginRecordingPass {
                                start_frame: start,
                                punch_range: self.configured_punch_range,
                            }
                        }
                    }
                }
                RecordTransportPhase::Playing => self.punch_in_at_playhead(any_track_armed),
                RecordTransportPhase::Recording {
                    take_start_frame, ..
                } => self.finish_recording_keep_playing(take_start_frame),
            },

            CMD_TRANSPORT_PUNCH_OUT => match self.phase {
                RecordTransportPhase::Recording {
                    take_start_frame, ..
                } => self.finish_recording_keep_playing(take_start_frame),
                _ => {
                    let msg = String::from("Transport is not currently recording.");
                    TransportTransitionEffect::NoOpWithHint(msg)
                }
            },

            CMD_TRANSPORT_PLAY => match self.phase {
                RecordTransportPhase::RecordReady => {
                    self.dispatch_command(CMD_TRANSPORT_RECORD, any_track_armed)
                }
                RecordTransportPhase::Stopped => {
                    let start = self
                        .selection_start_frame
                        .saturating_sub(self.pre_roll_frames);
                    self.playhead_frame = start;
                    self.armed_for_punch_record = false;
                    self.phase = RecordTransportPhase::Playing;
                    self.last_hint = None;
                    TransportTransitionEffect::BeginPlaybackOnly { start_frame: start }
                }
                RecordTransportPhase::Playing | RecordTransportPhase::Recording { .. } => {
                    TransportTransitionEffect::NoOpWithHint(String::from("Already rolling."))
                }
            },

            // Spacebar (`transport.toggle`):
            // - In `RecordReady` -> starts the armed record pass (`#1820`)!
            // - In `Stopped` -> starts normal playback.
            // - In `Playing` or `Recording` -> stops transport (sealing any active take).
            CMD_TRANSPORT_TOGGLE => match self.phase {
                RecordTransportPhase::RecordReady => {
                    self.dispatch_command(CMD_TRANSPORT_RECORD, any_track_armed)
                }
                RecordTransportPhase::Stopped => {
                    self.dispatch_command(CMD_TRANSPORT_PLAY, any_track_armed)
                }
                RecordTransportPhase::Playing | RecordTransportPhase::Recording { .. } => {
                    self.dispatch_command(CMD_TRANSPORT_STOP, any_track_armed)
                }
            },

            CMD_TRANSPORT_STOP => match self.phase {
                RecordTransportPhase::Stopped => {
                    self.armed_for_punch_record = false;
                    TransportTransitionEffect::NoOpWithHint(String::from("Already stopped."))
                }
                RecordTransportPhase::RecordReady => {
                    self.phase = RecordTransportPhase::Stopped;
                    self.armed_for_punch_record = false;
                    self.last_hint = None;
                    TransportTransitionEffect::CancelRecordReady
                }
                RecordTransportPhase::Playing => {
                    self.phase = RecordTransportPhase::Stopped;
                    self.armed_for_punch_record = false;
                    self.last_hint = None;
                    TransportTransitionEffect::StopPlaybackOnly
                }
                RecordTransportPhase::Recording {
                    take_start_frame, ..
                } => {
                    let captured_range = SampleRange {
                        start: take_start_frame,
                        end: self.playhead_frame.max(take_start_frame),
                    };
                    self.phase = RecordTransportPhase::Stopped;
                    self.armed_for_punch_record = false;
                    self.last_hint = None;
                    TransportTransitionEffect::SealTakeAndStop { captured_range }
                }
            },

            unknown => TransportTransitionEffect::NoOpWithHint(format!(
                "unrecognized transport command '{unknown}'"
            )),
        }
    }

    pub(crate) fn punch_in_at_playhead(
        &mut self,
        any_track_armed: bool,
    ) -> TransportTransitionEffect {
        if !any_track_armed {
            let msg = String::from("No audio track is record-enabled (R) for live punch-in.");
            self.last_hint = Some(msg.clone());
            TransportTransitionEffect::NoOpWithHint(msg)
        } else {
            let start = self.playhead_frame;
            self.armed_for_punch_record = false;
            self.phase = RecordTransportPhase::Recording {
                take_start_frame: start,
                punch_range: None,
            };
            self.last_hint = None;
            TransportTransitionEffect::BeginRecordingPass {
                start_frame: start,
                punch_range: None,
            }
        }
    }

    pub(crate) fn finish_recording_keep_playing(
        &mut self,
        take_start_frame: u64,
    ) -> TransportTransitionEffect {
        let captured_range = SampleRange {
            start: take_start_frame,
            end: self.playhead_frame.max(take_start_frame),
        };
        self.configured_punch_range = None;
        self.armed_for_punch_record = false;
        self.phase = RecordTransportPhase::Playing;
        self.last_hint = None;
        TransportTransitionEffect::SealTakeAndKeepPlaying { captured_range }
    }
}

// ============================================================================
// 6. `craft-atomic` Fault-Safe Staged File Finalization (`SoundCraft` #913 Fix)
// ============================================================================

/// Abstraction matching `craft-atomic`'s `AtomicFs` (`sync_file -> rename -> sync_dir`),
/// enabling deterministic fault-injection testing alongside physical OS durability.
pub trait AtomicTakeFs: Send + Sync {
    fn atomic_write_take(
        &self,
        destination: &Path,
        writer_fn: &mut dyn FnMut(&mut File) -> io::Result<()>,
    ) -> Result<(), VxRecordError>;

    fn sweep_orphan_staging_files(&self, folder: &Path, min_age: Duration) -> usize;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StdAtomicTakeFs;

impl StdAtomicTakeFs {
    pub const fn new() -> Self {
        Self
    }
}

pub(crate) fn build_staging_sibling_path(destination: &Path) -> PathBuf {
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    let stem = destination
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("take.wav");
    let pid = std::process::id();
    let seq = ATOMIC_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{stem}.{pid}-{seq}.craft_tmp"))
}

pub(crate) fn rename_with_windows_lock_backoff(from: &Path, to: &Path) -> io::Result<()> {
    let mut delay_ms = 4_u64;
    let mut elapsed_ms = 0_u64;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) => {
                let transient = err.kind() == io::ErrorKind::PermissionDenied;
                if !transient || elapsed_ms >= 200 {
                    return Err(err);
                }
                thread::sleep(Duration::from_millis(delay_ms));
                elapsed_ms += delay_ms;
                delay_ms = (delay_ms * 2).min(64);
            }
        }
    }
}

#[cfg(unix)]
pub(crate) fn sync_parent_directory_best_effort(parent: &Path) -> io::Result<()> {
    match File::open(parent) {
        Ok(dir_file) => match dir_file.sync_all() {
            Ok(()) => Ok(()),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::Unsupported
                        | io::ErrorKind::InvalidInput
                        | io::ErrorKind::PermissionDenied
                ) =>
            {
                Ok(())
            }
            Err(err) => Err(err),
        },
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => Ok(()),
        Err(err) => Err(err),
    }
}

#[cfg(not(unix))]
pub(crate) fn sync_parent_directory_best_effort(_parent: &Path) -> io::Result<()> {
    Ok(())
}

impl AtomicTakeFs for StdAtomicTakeFs {
    fn atomic_write_take(
        &self,
        destination: &Path,
        writer_fn: &mut dyn FnMut(&mut File) -> io::Result<()>,
    ) -> Result<(), VxRecordError> {
        let parent = destination.parent().unwrap_or_else(|| Path::new("."));
        if let Err(err) = fs::create_dir_all(parent) {
            return Err(VxRecordError::TakeCommitFailed {
                target_path: destination.to_path_buf(),
                kept_staging_path: None,
                reason: format!("unable to create destination folder: {err}"),
            });
        }
        let staging_path = build_staging_sibling_path(destination);
        let mut staging_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging_path)
            .map_err(|err| VxRecordError::TakeCommitFailed {
                target_path: destination.to_path_buf(),
                kept_staging_path: None,
                reason: format!("unable to open staging file: {err}"),
            })?;

        if let Err(err) = writer_fn(&mut staging_file) {
            drop(staging_file);
            let _ = fs::remove_file(&staging_path);
            return Err(VxRecordError::TakeCommitFailed {
                target_path: destination.to_path_buf(),
                kept_staging_path: None,
                reason: format!("payload write failed before commit: {err}"),
            });
        }

        if let Err(err) = staging_file.flush().and_then(|()| staging_file.sync_all()) {
            drop(staging_file);
            return Err(VxRecordError::TakeCommitFailed {
                target_path: destination.to_path_buf(),
                kept_staging_path: Some(staging_path),
                reason: format!("physical storage sync_all failed: {err}"),
            });
        }
        drop(staging_file);

        if let Err(err) = rename_with_windows_lock_backoff(&staging_path, destination) {
            return Err(VxRecordError::TakeCommitFailed {
                target_path: destination.to_path_buf(),
                kept_staging_path: Some(staging_path),
                reason: format!("atomic rename failed: {err}"),
            });
        }

        if let Err(err) = sync_parent_directory_best_effort(parent) {
            return Err(VxRecordError::DirectorySyncWarning {
                committed_path: destination.to_path_buf(),
                reason: err.to_string(),
            });
        }

        Ok(())
    }

    fn sweep_orphan_staging_files(&self, folder: &Path, min_age: Duration) -> usize {
        let Ok(entries) = fs::read_dir(folder) else {
            return 0;
        };
        let now = SystemTime::now();
        let mut removed = 0_usize;
        for entry in entries.flatten() {
            let path = entry.path();
            let is_craft_tmp = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| name.starts_with('.') && name.ends_with(".craft_tmp"));
            if !is_craft_tmp {
                continue;
            }
            let mature = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|mtime| now.duration_since(mtime).ok())
                .is_some_and(|age| age >= min_age);
            if mature && fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
        removed
    }
}
