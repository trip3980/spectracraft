// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! VectraCraft Stage 1 dry performance regeneration, Stage 2 surgical dry region editing,
//! modal string physics, cue instructions, voicing conditioning, and pitch audit crate.
//! Invariants: zero source PCM in packets; zero non-test `.unwrap()`/`.expect()`.

#![forbid(unsafe_code)]

pub use vc_core::{digest, dsp, valid_rate, CancellationToken, Result};

pub mod equal_depth_canvas;
pub mod four_layer_triangulation;
pub mod ingest_router;
pub mod real_recording_acoustic_guard_and_healer;
pub mod region_edit;
pub mod reperform;
pub mod rosetta_swatches;
pub mod rosetta_v2_contract;
pub mod scvec_v2_engine;
pub mod soft_track_rerecorder;
pub mod string_state;
pub mod vector_bezier;
