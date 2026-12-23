// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! SpectraCraft Stage 1 dry performance regeneration, Stage 2 surgical dry region editing,
//! modal string physics, cue instructions, voicing conditioning, and pitch audit crate.
//! Invariants: zero source PCM in packets; zero non-test `.unwrap()`/`.expect()`.

#![forbid(unsafe_code)]

pub use sc_core::{digest, dsp, valid_rate, CancellationToken, Result};

pub mod region_edit;
pub mod reperform;
pub mod string_state;
pub mod vector_bezier;
