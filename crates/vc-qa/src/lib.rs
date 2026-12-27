// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! VectraCraft QA, independent acoustic verification, perceptual metrics,
//! recorded-source qualification, and vector-layer audit crate.

#![forbid(unsafe_code)]

pub use vc_core::{digest, dsp, Result};

pub mod baseline_repeatability;
pub mod metrics;
pub mod qa;
pub mod research_diagnostics;
pub mod source_qualification;
pub mod vector_audit;

/// Supported audio sample-rate window (8 kHz ..= 96 kHz).
pub fn valid_rate(rate: u32) -> bool {
    (8000..=96000).contains(&rate)
}

/// Deterministic SHA-256 over the little-endian IEEE-754 bytes of a mono `f32` PCM slice.
pub fn sha256_f32_slice(samples: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(samples.len().saturating_mul(4));
    for &sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    digest::sha256(&bytes)
}
