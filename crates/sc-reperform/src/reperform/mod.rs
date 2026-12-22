//! Modular Stage 1 dry-performance domain submodules (`cues`, `capabilities`, `voicing`, `pitch_audit`).

pub mod capabilities;
pub mod cues;
pub mod pitch_audit;
pub mod voicing;

pub use crate::vector_bezier::{
    decompose_note_pitch_spine, BezierAnchor2D, BezierAnchorKind, MonotoneBezierCurve,
    NoteVectorBezierPatch, PitchSpineDecomposition,
};
pub use capabilities::*;
pub use cues::*;
pub use pitch_audit::*;
pub use voicing::*;
