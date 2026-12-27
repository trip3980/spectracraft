// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Thin audio-editor and DAW interchange compatibility layer.
//!
//! Exports standard lossless WAV stems, sample-accurate markers, and serialized
//! [`EngineStateSnapshot`] preset chunks for external editors without coupling
//! to any proprietary closed host SDK or altering the five-stage DSP pipeline.
//!
//! Supported targets behind the [`EditorInterchangeAdapter`] interface:
//! - **Adobe Audition** (`audition`): WAV stems + Audition Markers Panel TSV + `.sesx` session XML.
//! - **Logic Pro** (`logic`): WAV stems + sample-accurate marker CSV + AU/ARA interchange JSON.
//! - **Standard DAW / Audio Editor** (`daw`): WAV stems + RFC-4180 marker CSV + interchange JSON.
//! - **ArtCraft SoundCraft** (`soundcraft`): WAV stems under `Audio Files/` + `.scraft.json`
//!   descriptor aligned with `craft-scraft-format` (`Source`, `TrackKind`, `MemoryLocation`).

use crate::{
    book_priors::CachedHdrVectorStems,
    digest::sha256,
    pipeline::{
        write_wav_f32_atomic_with_hash, write_wav_i24_tpdf_atomic_with_hash, EngineStateSnapshot,
    },
    region_edit::RegionFixAction,
    reperform::{EvidenceStatus, Performance},
    report_export::{atomic_write_bytes, encode_session_markers_smf_craft, SmfCueSpec},
    Result, VectorRegionPin,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static STAGE_NONCE: AtomicU64 = AtomicU64::new(1);

/// Supported external audio-editor / DAW interchange targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorTarget {
    AdobeAudition,
    LogicPro,
    GenericDaw,
    SoundCraft,
}

impl EditorTarget {
    pub const ALL: [EditorTarget; 4] = [
        EditorTarget::AdobeAudition,
        EditorTarget::LogicPro,
        EditorTarget::GenericDaw,
        EditorTarget::SoundCraft,
    ];

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "audition" | "adobe_audition" | "adobe-audition" => Some(Self::AdobeAudition),
            "logic" | "logic_pro" | "logic-pro" => Some(Self::LogicPro),
            "daw" | "generic" | "generic_daw" | "standard" => Some(Self::GenericDaw),
            "soundcraft" | "artcraft" | "scraft" => Some(Self::SoundCraft),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::AdobeAudition => "audition",
            Self::LogicPro => "logic",
            Self::GenericDaw => "daw",
            Self::SoundCraft => "soundcraft",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AdobeAudition => "Adobe Audition",
            Self::LogicPro => "Logic Pro",
            Self::GenericDaw => "Standard DAW / Audio Editor",
            Self::SoundCraft => "ArtCraft SoundCraft",
        }
    }

    pub(crate) fn stem_subdir(self) -> &'static str {
        match self {
            // Matches craft-scraft-format's session `Audio Files` convention.
            Self::SoundCraft => "Audio Files",
            _ => "stems",
        }
    }
}

/// Output WAV sample encoding for exported interchange stems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportBitDepth {
    Int24Tpdf,
    Float32,
}

impl ExportBitDepth {
    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "24" | "int24" | "pcm24" | "24bit" | "int24_tpdf" => Some(Self::Int24Tpdf),
            "32" | "f32" | "float32" | "32bit" => Some(Self::Float32),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Int24Tpdf => "24-bit PCM (TPDF dither)",
            Self::Float32 => "32-bit IEEE float",
        }
    }

    pub fn bits(self) -> u16 {
        match self {
            Self::Int24Tpdf => 24,
            Self::Float32 => 32,
        }
    }
}

/// Semantic category of an exported timeline marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerKind {
    Onset,
    SurgicalRegion,
    UncertainFrame,
    CuePoint,
}

impl MarkerKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Onset => "Onset",
            Self::SurgicalRegion => "SurgicalRegion",
            Self::UncertainFrame => "Uncertain",
            Self::CuePoint => "Cue",
        }
    }
}

/// A portable session marker exported alongside WAV stems.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionMarker {
    pub name: String,
    pub start_s: f64,
    pub duration_s: f64,
    pub kind: MarkerKind,
    #[serde(default)]
    pub comment: String,
}

/// A single mono stem buffer to emit inside an interchange bundle.
pub struct StemTrack<'a> {
    pub name: &'a str,
    pub slug: &'a str,
    pub samples: &'a [f32],
}

/// Input parameters for [`export_for_editor`].
pub struct InterchangeExportRequest<'a> {
    pub session_title: &'a str,
    pub sample_rate: u32,
    pub bit_depth: ExportBitDepth,
    pub target: EditorTarget,
    pub stems: &'a [StemTrack<'a>],
    pub markers: &'a [SessionMarker],
    pub engine_state: Option<&'a EngineStateSnapshot>,
    pub source_signature_note: Option<&'a str>,
}

/// SHA-256 verified record of a single file written into an interchange folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrittenAsset {
    pub role: String,
    pub relative_path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Receipt returned after a successful interchange bundle export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterchangeReceipt {
    pub schema_version: u32,
    pub target_id: String,
    pub target_name: String,
    pub session_title: String,
    pub sample_rate: u32,
    pub bit_depth: String,
    pub stem_count: usize,
    pub marker_count: usize,
    pub original_audio_opened: bool,
    pub assets: Vec<WrittenAsset>,
}

/// Metadata passed to each thin [`EditorInterchangeAdapter`] implementation after
/// common lossless WAV stems and optional [`EngineStateSnapshot`] are written.
pub struct WrittenStemInfo {
    pub name: String,
    pub slug: String,
    pub relative_path: String,
    pub sample_count: usize,
    pub sha256: String,
}

pub struct InterchangeWriteContext<'a> {
    pub session_title: &'a str,
    pub session_slug: &'a str,
    pub sample_rate: u32,
    pub bit_depth: ExportBitDepth,
    pub stems: &'a [WrittenStemInfo],
    pub markers: &'a [SessionMarker],
    pub engine_state: Option<&'a EngineStateSnapshot>,
    pub source_signature_note: Option<&'a str>,
}

/// Thin, extensible interface for target-specific editor/DAW session files.
///
/// New DAWs or plugin bridges can implement this trait without touching
/// Stage 1–5 DSP, WAV emission, or atomic persistence.
pub trait EditorInterchangeAdapter {
    fn target(&self) -> EditorTarget;
    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>>;
}

/// Derive standard timeline markers (note onsets + contiguous uncertain-evidence spans)
/// directly from extracted Stage 1 performance cues.
pub fn markers_from_performance(perf: &Performance) -> Vec<SessionMarker> {
    let mut markers = Vec::new();
    for (idx, note) in perf.notes.iter().enumerate() {
        let mut hz_vals: Vec<f64> = note
            .hz
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .collect();
        hz_vals.sort_by(f64::total_cmp);
        let median_hz = if hz_vals.is_empty() {
            0.0
        } else {
            hz_vals[hz_vals.len() / 2]
        };
        let duration_s = (note.end - note.start).max(0.0);
        let comment = if median_hz > 0.0 {
            format!("Stage 1 note cue ({median_hz:.1} Hz)")
        } else {
            "Stage 1 note cue".to_string()
        };
        markers.push(SessionMarker {
            name: format!("Note {:02}", idx + 1),
            start_s: note.start.max(0.0),
            duration_s,
            kind: MarkerKind::Onset,
            comment,
        });
    }

    // Group contiguous uncertain frames into range markers so engineers can inspect them.
    let hop_s = if perf.hop_s.is_finite() {
        perf.hop_s.max(0.005)
    } else {
        0.005
    };
    let mut uncertain_start: Option<f64> = None;
    let mut uncertain_end: f64 = 0.0;
    let mut uncertain_idx = 0usize;
    for frame in &perf.frame_evidence {
        if frame.status == EvidenceStatus::Uncertain {
            let t = if frame.time_s.is_finite() {
                frame.time_s.max(0.0)
            } else {
                0.0
            };
            if let Some(start) = uncertain_start {
                if t > uncertain_end + 0.5 * hop_s || t + 1e-9 < start {
                    uncertain_idx += 1;
                    markers.push(SessionMarker {
                        name: format!("Uncertain {:02}", uncertain_idx),
                        start_s: start,
                        duration_s: (uncertain_end - start).max(0.0),
                        kind: MarkerKind::UncertainFrame,
                        comment: "Uncertain cue evidence preserved from Stage 1 analysis"
                            .to_string(),
                    });
                    uncertain_start = Some(t);
                    uncertain_end = t + hop_s;
                } else {
                    uncertain_end = (t + hop_s).max(uncertain_end);
                }
            } else {
                uncertain_start = Some(t);
                uncertain_end = t + hop_s;
            }
        } else if let Some(start) = uncertain_start.take() {
            uncertain_idx += 1;
            markers.push(SessionMarker {
                name: format!("Uncertain {:02}", uncertain_idx),
                start_s: start,
                duration_s: (uncertain_end - start).max(0.0),
                kind: MarkerKind::UncertainFrame,
                comment: "Uncertain cue evidence preserved from Stage 1 analysis".to_string(),
            });
        }
    }
    if let Some(start) = uncertain_start {
        uncertain_idx += 1;
        markers.push(SessionMarker {
            name: format!("Uncertain {:02}", uncertain_idx),
            start_s: start,
            duration_s: (uncertain_end - start).max(0.0),
            kind: MarkerKind::UncertainFrame,
            comment: "Uncertain cue evidence preserved from Stage 1 analysis".to_string(),
        });
    }

    markers.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
    markers
}

/// Canonical stem slugs for Law-29 pre-split physical vector stems inside DAW bundles.
pub const VECTOR_STEM_SLUGS: [&str; 4] = [
    "vector-core-strings",
    "vector-pluck-detail",
    "vector-wood-body",
    "vector-stage-depth",
];

/// Optional stem slug for the subtracted unpitched trash-bin residual (`Solo Removed Air`).
pub const VECTOR_REMOVED_AIR_SLUG: &str = "vector-removed-air";

fn region_fix_action_label(action: RegionFixAction) -> &'static str {
    match action {
        RegionFixAction::Straighten => "Straighten",
        RegionFixAction::Smooth => "Smooth",
        RegionFixAction::ReduceNoise => "Reduce Noise",
        RegionFixAction::Stabilize => "Stabilize",
        RegionFixAction::NoteOnly => "Note Only",
        RegionFixAction::HealGlitch => "Heal Glitch",
        RegionFixAction::TightenTail => "Tighten Tail",
        RegionFixAction::QuietHiss => "Quiet Hiss",
        RegionFixAction::BalanceBody => "Balance Body",
    }
}

/// Build [`StemTrack`] descriptors for the cached Law-29 pre-split physical vector layers
/// (`Core Strings`, `Pluck Detail`, `Wooden Body`, `Stage Depth`, plus optional `Removed Air`).
/// Empty buffers are automatically skipped so [`export_for_editor`] never receives a zero-sample track.
pub fn vector_stem_tracks_from_cached(
    stems: &CachedHdrVectorStems,
    include_removed_air: bool,
) -> Vec<StemTrack<'_>> {
    let mut out = Vec::with_capacity(5);
    let core_layers: [(&str, &str, &[f32]); 4] = [
        (
            "Vector Core Strings (Law 29)",
            VECTOR_STEM_SLUGS[0],
            &stems.dry_core_strings_mono,
        ),
        (
            "Vector Pluck Transient Detail (Law 29)",
            VECTOR_STEM_SLUGS[1],
            &stems.pluck_transient_detail_mono,
        ),
        (
            "Vector Concert Wooden Body (Law 29)",
            VECTOR_STEM_SLUGS[2],
            &stems.fullness_wood_bloom_mono,
        ),
        (
            "Vector Wooden Stage Depth (Law 29)",
            VECTOR_STEM_SLUGS[3],
            &stems.wooden_stage_depth_mono,
        ),
    ];
    for (name, slug, samples) in core_layers {
        if !samples.is_empty() {
            out.push(StemTrack {
                name,
                slug,
                samples,
            });
        }
    }
    if include_removed_air && !stems.discarded_trash_bin_mono.is_empty() {
        out.push(StemTrack {
            name: "Vector Removed Air (Trash Bin)",
            slug: VECTOR_REMOVED_AIR_SLUG,
            samples: &stems.discarded_trash_bin_mono,
        });
    }
    out
}

/// Combine Stage 1 performance cue markers with non-destructive `P1..P8` [`VectorRegionPin`]
/// touch-up markers (`MarkerKind::SurgicalRegion`), sorted monotonically by `start_s`.
pub fn markers_from_performance_and_pins(
    perf: Option<&Performance>,
    pins: &[VectorRegionPin],
) -> Vec<SessionMarker> {
    let mut markers = perf.map(markers_from_performance).unwrap_or_default();
    for pin in pins {
        if !pin.start_s.is_finite() || !pin.end_s.is_finite() {
            continue;
        }
        let start_s = pin.start_s.min(pin.end_s).max(0.0);
        let end_s = pin.end_s.max(pin.start_s).max(start_s);
        let pass = pin.pass_step.clamp(1, 8);
        let action_label = region_fix_action_label(pin.action);
        let strength_pct = (if pin.strength.is_finite() {
            pin.strength.clamp(0.0, 1.0)
        } else {
            0.55
        } * 100.0)
            .round() as i32;
        let band_note = match (pin.min_hz, pin.max_hz) {
            (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() && hi > lo => {
                format!(" [{lo:.0}-{hi:.0} Hz 2-D thread]")
            }
            _ => String::new(),
        };
        markers.push(SessionMarker {
            name: format!("Pin {} (P{pass}/8 {action_label})", pin.pin_id),
            start_s,
            duration_s: (end_s - start_s).max(0.0),
            kind: MarkerKind::SurgicalRegion,
            comment: format!(
                "Anchor-locked vector touch-up P{pass}/8 ({action_label}, {strength_pct}% strength){band_note}"
            ),
        });
    }
    markers.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
    markers
}

/// Export lossless WAV stems, serialized engine state, and target-specific editor files.
pub fn export_for_editor(
    out_dir: &Path,
    req: &InterchangeExportRequest<'_>,
) -> Result<InterchangeReceipt> {
    let adapter: Box<dyn EditorInterchangeAdapter> = match req.target {
        EditorTarget::AdobeAudition => Box::new(AdobeAuditionAdapter),
        EditorTarget::LogicPro => Box::new(LogicProAdapter),
        EditorTarget::GenericDaw => Box::new(GenericDawAdapter),
        EditorTarget::SoundCraft => Box::new(SoundCraftAdapter),
    };
    export_with_adapter_protected(out_dir, req, adapter.as_ref(), None)
}

/// Export a DAW interchange bundle while guaranteeing that NO file written into `out_dir`
/// can overwrite `protected_source` (including symlinked parents, relative aliases, or
/// colliding stem slugs like `stems/dry.wav`) and staging all outputs before commit (Audit H02).
pub fn export_for_editor_protected(
    out_dir: &Path,
    req: &InterchangeExportRequest<'_>,
    protected_source: Option<&Path>,
) -> Result<InterchangeReceipt> {
    let adapter: Box<dyn EditorInterchangeAdapter> = match req.target {
        EditorTarget::AdobeAudition => Box::new(AdobeAuditionAdapter),
        EditorTarget::LogicPro => Box::new(LogicProAdapter),
        EditorTarget::GenericDaw => Box::new(GenericDawAdapter),
        EditorTarget::SoundCraft => Box::new(SoundCraftAdapter),
    };
    export_with_adapter_protected(out_dir, req, adapter.as_ref(), protected_source)
}

/// Export using any caller-supplied [`EditorInterchangeAdapter`] implementation.
pub fn export_with_adapter(
    out_dir: &Path,
    req: &InterchangeExportRequest<'_>,
    adapter: &dyn EditorInterchangeAdapter,
) -> Result<InterchangeReceipt> {
    export_with_adapter_protected(out_dir, req, adapter, None)
}

/// Staged DAW bundle export enforcing source-file overwrite protection before committing any file (Audit H02).
pub fn export_with_adapter_protected(
    out_dir: &Path,
    req: &InterchangeExportRequest<'_>,
    adapter: &dyn EditorInterchangeAdapter,
    protected_source: Option<&Path>,
) -> Result<InterchangeReceipt> {
    if !crate::valid_rate(req.sample_rate) {
        return Err(format!("Unsupported sample rate {} Hz", req.sample_rate).into());
    }
    if req.stems.is_empty() {
        return Err("At least one audio stem is required for DAW interchange export".into());
    }
    for stem in req.stems {
        if stem.samples.is_empty() {
            return Err(format!("Stem '{}' has zero samples", stem.name).into());
        }
    }

    let target = adapter.target();
    let stem_dir_rel = target.stem_subdir();

    // Precompute stem slugs and preflight against protected source BEFORE creating any files.
    let mut planned_slugs = Vec::with_capacity(req.stems.len());
    let mut used_slugs = std::collections::HashSet::new();
    for (idx, stem) in req.stems.iter().enumerate() {
        let base_slug = sanitize_slug(stem.slug, &format!("stem-{}", idx + 1));
        let mut slug = base_slug.clone();
        let mut suffix = 2usize;
        while !used_slugs.insert(slug.clone()) {
            slug = format!("{base_slug}-{suffix}");
            suffix += 1;
        }
        let rel_path = format!("{stem_dir_rel}/{slug}.wav");
        if let Some(src) = protected_source {
            if crate::app_session::paths_refer_to_same_file(src, &out_dir.join(&rel_path)) {
                return Err(
                    "Refusing to overwrite the original source recording with a DAW bundle stem; choose a separate export folder"
                        .into(),
                );
            }
        }
        planned_slugs.push((slug, rel_path));
    }

    // Stage all bundle files into a sibling temporary directory first so failures or
    // protected-path collisions never leave a partial bundle or overwrite live files.
    let stage_parent = out_dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(stage_parent)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let nonce = STAGE_NONCE.fetch_add(1, Ordering::Relaxed);
    let stage_dir = stage_parent.join(format!(
        ".vectracraft-daw-stage-{}-{nanos}-{nonce}",
        std::process::id()
    ));
    let backup_dir = stage_parent.join(format!(
        ".vectracraft-daw-backup-{}-{nanos}-{nonce}",
        std::process::id()
    ));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&stage_dir)?;
    }
    #[cfg(not(unix))]
    {
        std::fs::DirBuilder::new().create(&stage_dir)?;
    }
    let stage_stem_dir = stage_dir.join(stem_dir_rel);
    std::fs::create_dir_all(&stage_stem_dir)?;

    let staged_result: Result<InterchangeReceipt> = (|| {
        let mut assets = Vec::new();
        let mut written_stems = Vec::new();
        for (stem, (slug, rel_path)) in req.stems.iter().zip(planned_slugs) {
            let abs_path = stage_dir.join(&rel_path);
            let written = match req.bit_depth {
                ExportBitDepth::Int24Tpdf => {
                    write_wav_i24_tpdf_atomic_with_hash(&abs_path, req.sample_rate, stem.samples)?
                }
                ExportBitDepth::Float32 => {
                    write_wav_f32_atomic_with_hash(&abs_path, req.sample_rate, stem.samples)?
                }
            };
            assets.push(WrittenAsset {
                role: format!("stem:{slug}"),
                relative_path: rel_path.clone(),
                sha256: written.sha256.clone(),
                bytes: written.bytes,
            });
            written_stems.push(WrittenStemInfo {
                name: stem.name.to_string(),
                slug,
                relative_path: rel_path,
                sample_count: stem.samples.len(),
                sha256: written.sha256,
            });
        }

        if let Some(state) = req.engine_state {
            let rel = "vectracraft-state.json";
            let bytes = serde_json::to_vec_pretty(state)?;
            assets.push(write_asset(&stage_dir, rel, "engine_state", &bytes)?);
        }

        let clean_session_title =
            sanitize_display_text(req.session_title, "VectraCraft Session", 160);
        let session_slug = sanitize_slug(&clean_session_title, "vectracraft-session");
        let ctx = InterchangeWriteContext {
            session_title: &clean_session_title,
            session_slug: &session_slug,
            sample_rate: req.sample_rate,
            bit_depth: req.bit_depth,
            stems: &written_stems,
            markers: req.markers,
            engine_state: req.engine_state,
            source_signature_note: req.source_signature_note,
        };

        let editor_assets = adapter.emit_editor_files(&stage_dir, &ctx)?;
        assets.extend(editor_assets);

        // Emit universal 960-PPQ Standard MIDI File (`cues-markers.mid`) via isolated `craft-midi`
        // wrapper so Logic Pro, SoundCraft, Audition, and standard DAWs can import tempo-locked
        // cue markers and note guides directly alongside lossless WAV stems.
        let smf_cues: Vec<SmfCueSpec> = req
            .markers
            .iter()
            .map(|m| {
                let midi_note = match m.kind {
                    MarkerKind::Onset | MarkerKind::CuePoint => Some(60),
                    MarkerKind::SurgicalRegion => Some(64),
                    MarkerKind::UncertainFrame => None,
                };
                SmfCueSpec {
                    name: if m.comment.trim().is_empty() {
                        m.name.clone()
                    } else {
                        format!("{} ({})", m.name, m.comment)
                    },
                    start_s: m.start_s,
                    duration_s: m.duration_s,
                    midi_note,
                    velocity: 92,
                }
            })
            .collect();
        let smf_bytes = encode_session_markers_smf_craft(&clean_session_title, &smf_cues)?;
        assets.push(write_asset(
            &stage_dir,
            "cues-markers.mid",
            "midi_cues_smf",
            &smf_bytes,
        )?);

        let receipt = InterchangeReceipt {
            schema_version: 1,
            target_id: target.id().to_string(),
            target_name: target.display_name().to_string(),
            session_title: clean_session_title,
            sample_rate: req.sample_rate,
            bit_depth: req.bit_depth.label().to_string(),
            stem_count: written_stems.len(),
            marker_count: req.markers.len(),
            original_audio_opened: false,
            assets,
        };

        let receipt_bytes = serde_json::to_vec_pretty(&receipt)?;
        atomic_write_bytes(&stage_dir.join("interchange-receipt.json"), &receipt_bytes)?;

        // Final exhaustive preflight over EVERY staged relative path against traversal and protected_source.
        let mut commit_rel_paths: Vec<String> = receipt
            .assets
            .iter()
            .map(|a| a.relative_path.clone())
            .collect();
        commit_rel_paths.push("interchange-receipt.json".to_string());
        for rel in &commit_rel_paths {
            validate_safe_relative_bundle_path(rel)?;
        }
        if let Some(src) = protected_source {
            for rel in &commit_rel_paths {
                let final_dst = out_dir.join(rel);
                if crate::app_session::paths_refer_to_same_file(src, &final_dst) {
                    return Err(
                        "Refusing to overwrite the original source recording during DAW bundle commit"
                            .into(),
                    );
                }
            }
        }

        // Transactional commit into out_dir (Audit F08): atomic single-rename for fresh
        // destinations, or preflight + full backup/rollback when replacing an existing bundle.
        commit_staged_bundle(&stage_dir, out_dir, &commit_rel_paths, &backup_dir)?;
        Ok(receipt)
    })();

    let _ = std::fs::remove_dir_all(&stage_dir);
    staged_result
}

fn validate_safe_relative_bundle_path(rel: &str) -> Result<()> {
    if rel.is_empty() || rel.contains('\0') || rel.contains('\\') {
        return Err(format!("Unsafe DAW bundle relative path '{rel}'").into());
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return Err(format!("DAW bundle path '{rel}' must be relative").into());
    }
    let mut has_normal = false;
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(_) => has_normal = true,
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err(format!("DAW bundle path '{rel}' escapes export directory").into());
            }
        }
    }
    if !has_normal {
        return Err(format!("DAW bundle path '{rel}' has no target filename").into());
    }
    Ok(())
}

/// Commit a fully staged bundle into `out_dir` transactionally (Audit F08).
///
/// - For a non-existent destination, publishes via a single directory rename.
/// - For an existing destination, validates every target path before mutation, backs up every
///   overwritten file into `backup_dir`, and rolls back every overwritten/created entry if any
///   commit step fails. `backup_dir` is removed only after commit succeeds or rollback finishes
///   without error, so recovery data is never destroyed prematurely.
fn commit_staged_bundle(
    stage_dir: &Path,
    out_dir: &Path,
    commit_rel_paths: &[String],
    backup_dir: &Path,
) -> Result<()> {
    for rel in commit_rel_paths {
        validate_safe_relative_bundle_path(rel)?;
    }
    if !out_dir.exists() && std::fs::rename(stage_dir, out_dir).is_ok() {
        return Ok(());
    }
    if out_dir.exists() && !out_dir.is_dir() {
        return Err(format!(
            "DAW export destination '{}' exists and is not a directory",
            out_dir.display()
        )
        .into());
    }

    // Preflight: ensure no planned destination file path collides with an existing directory.
    for rel in commit_rel_paths {
        let final_dst = out_dir.join(rel);
        let dst_is_dir = std::fs::symlink_metadata(&final_dst)
            .map(|m| m.is_dir())
            .unwrap_or(false)
            || final_dst.is_dir();
        if dst_is_dir {
            return Err(format!(
                "Cannot overwrite directory '{}' with DAW bundle file '{rel}'",
                final_dst.display()
            )
            .into());
        }
    }

    let out_dir_existed = out_dir.exists();
    if !out_dir_existed {
        std::fs::create_dir_all(out_dir)?;
    }

    let mut committed: Vec<(PathBuf, Option<PathBuf>)> = Vec::with_capacity(commit_rel_paths.len());
    let mut created_dirs: Vec<PathBuf> = Vec::new();

    let commit_err = (|| -> Result<()> {
        for rel in commit_rel_paths {
            let staged_file = stage_dir.join(rel);
            let final_dst = out_dir.join(rel);
            if !staged_file.is_file() {
                return Err(format!(
                    "Staged DAW bundle artifact '{}' is missing before commit",
                    staged_file.display()
                )
                .into());
            }
            let dst_meta = std::fs::symlink_metadata(&final_dst).ok();
            if dst_meta.as_ref().is_some_and(|m| m.is_dir()) || final_dst.is_dir() {
                return Err(format!(
                    "Cannot overwrite directory '{}' with DAW bundle file '{rel}'",
                    final_dst.display()
                )
                .into());
            }

            if let Some(meta) = dst_meta {
                if meta.file_type().is_symlink() && !final_dst.exists() {
                    // Dangling symlink cannot be copied with std::fs::copy; unlink cleanly before replacing.
                    std::fs::remove_file(&final_dst)?;
                    committed.push((final_dst.clone(), None));
                } else {
                    let backup_file = backup_dir.join(rel);
                    if let Some(parent) = backup_file.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::copy(&final_dst, &backup_file)?;
                    committed.push((final_dst.clone(), Some(backup_file)));
                }
            } else {
                if let Some(parent) = final_dst.parent() {
                    if !parent.exists() {
                        // Record each newly created directory component under out_dir.
                        let mut missing = Vec::new();
                        let mut cur = parent;
                        while !cur.exists() && cur != out_dir {
                            missing.push(cur.to_path_buf());
                            match cur.parent() {
                                Some(p) => cur = p,
                                None => break,
                            }
                        }
                        std::fs::create_dir_all(parent)?;
                        for dir in missing.into_iter().rev() {
                            created_dirs.push(dir);
                        }
                    }
                }
                committed.push((final_dst.clone(), None));
            }

            if std::fs::rename(&staged_file, &final_dst).is_err() {
                let bytes = std::fs::read(&staged_file)?;
                atomic_write_bytes(&final_dst, &bytes)?;
            }
        }
        Ok(())
    })();

    match commit_err {
        Ok(()) => {
            let _ = std::fs::remove_dir_all(backup_dir);
            Ok(())
        }
        Err(err) => {
            let mut rollback_errors: Vec<String> = Vec::new();
            for (dst, backup_opt) in committed.into_iter().rev() {
                match backup_opt {
                    Some(bak) => {
                        if std::fs::rename(&bak, &dst).is_err() {
                            match std::fs::read(&bak) {
                                Ok(bytes) => {
                                    if let Err(rb_err) = atomic_write_bytes(&dst, &bytes) {
                                        rollback_errors.push(format!(
                                            "restore '{}' from '{}': {rb_err}",
                                            dst.display(),
                                            bak.display()
                                        ));
                                    }
                                }
                                Err(rb_err) => {
                                    rollback_errors
                                        .push(format!("read backup '{}': {rb_err}", bak.display()));
                                }
                            }
                        }
                    }
                    None => {
                        if dst.exists() {
                            if let Err(rb_err) = std::fs::remove_file(&dst) {
                                rollback_errors.push(format!(
                                    "remove newly written '{}': {rb_err}",
                                    dst.display()
                                ));
                            }
                        }
                    }
                }
            }
            for dir in created_dirs.into_iter().rev() {
                let _ = std::fs::remove_dir(&dir);
            }
            if !out_dir_existed {
                let _ = std::fs::remove_dir(out_dir);
            }
            if rollback_errors.is_empty() {
                let _ = std::fs::remove_dir_all(backup_dir);
                Err(err)
            } else {
                Err(format!(
                    "DAW bundle commit failed ({err}); rollback incomplete (recovery backup retained at '{}'): {}",
                    backup_dir.display(),
                    rollback_errors.join("; ")
                )
                .into())
            }
        }
    }
}

fn write_asset(out_dir: &Path, rel_path: &str, role: &str, bytes: &[u8]) -> Result<WrittenAsset> {
    let abs = out_dir.join(rel_path);
    atomic_write_bytes(&abs, bytes)?;
    Ok(WrittenAsset {
        role: role.to_string(),
        relative_path: rel_path.to_string(),
        sha256: sha256(bytes),
        bytes: bytes.len() as u64,
    })
}

fn sanitize_slug(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        let low = ch.to_ascii_lowercase();
        if low.is_ascii_alphanumeric() {
            out.push(low);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn sanitize_display_text(raw: &str, fallback: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max_chars)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn neutralize_spreadsheet_formula(s: String) -> String {
    if s.starts_with(['=', '+', '-', '@', '\t', '\r'])
        || s.trim_start().starts_with(['=', '+', '-', '@'])
    {
        format!("'{s}")
    } else {
        s
    }
}

fn csv_escape(s: &str) -> String {
    let clean: String = s
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .collect();
    let safe = neutralize_spreadsheet_formula(clean);
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

fn tsv_sanitize(s: &str) -> String {
    let clean: String = s
        .chars()
        .filter_map(|c| match c {
            '\t' | '\r' | '\n' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    neutralize_spreadsheet_formula(clean)
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_control() && !matches!(ch, '\t' | '\n' | '\r') {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn clamp_marker_seconds(seconds: f64) -> f64 {
    if seconds.is_finite() {
        seconds.clamp(0.0, 86_400.0 * 10.0)
    } else {
        0.0
    }
}

fn format_hms_ms(seconds: f64) -> String {
    let clamped = clamp_marker_seconds(seconds);
    let total_ms = (clamped * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

fn sec_to_samples(seconds: f64, sample_rate: u32) -> u64 {
    let clamped = clamp_marker_seconds(seconds);
    (clamped * f64::from(sample_rate)).round() as u64
}

// ---------------------------------------------------------------------------
// 1. Adobe Audition adapter (Markers Panel TSV + Multitrack .sesx XML)
// ---------------------------------------------------------------------------

pub struct AdobeAuditionAdapter;

impl EditorInterchangeAdapter for AdobeAuditionAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::AdobeAudition
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        let mut written = Vec::new();

        // Standard Adobe Audition Markers Panel TSV format.
        let mut tsv = String::from("Name\tStart\tDuration\tTime Format\tType\tDescription\n");
        for m in ctx.markers {
            let marker_type = if clamp_marker_seconds(m.duration_s) > 0.001 {
                "Subclip"
            } else {
                "Cue"
            };
            tsv.push_str(&format!(
                "{}\t{}\t{}\tdecimal\t{}\t{}\n",
                tsv_sanitize(&m.name),
                format_hms_ms(m.start_s),
                format_hms_ms(m.duration_s),
                marker_type,
                tsv_sanitize(&m.comment),
            ));
        }
        written.push(write_asset(
            out_dir,
            "audition-markers.csv",
            "audition_markers_tsv",
            tsv.as_bytes(),
        )?);

        // Minimal standards-compliant Adobe Audition multitrack .sesx XML referencing relative stems.
        let max_samples = ctx.stems.iter().map(|s| s.sample_count).max().unwrap_or(0);
        let duration_s = max_samples as f64 / f64::from(ctx.sample_rate.max(1));
        let mut xml = String::new();
        xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n");
        xml.push_str("<!DOCTYPE sesx>\n");
        xml.push_str("<sesx version=\"1.9\">\n");
        xml.push_str(&format!(
            "  <session appVersion=\"14.0\" audioChannelType=\"mono\" bitDepth=\"{}\" duration=\"{:.6}\" sampleRate=\"{}\">\n",
            ctx.bit_depth.bits(),
            duration_s,
            ctx.sample_rate
        ));
        xml.push_str(&format!(
            "    <name>{}</name>\n",
            xml_escape(ctx.session_title)
        ));
        xml.push_str("    <tracks>\n");
        for (idx, stem) in ctx.stems.iter().enumerate() {
            let track_id = idx + 1;
            xml.push_str(&format!(
                "      <audioTrack automationLaneOpenState=\"false\" id=\"{track_id}\" index=\"{track_id}\" select=\"false\" visible=\"true\">\n"
            ));
            xml.push_str(&format!(
                "        <trackParameters><name>{}</name></trackParameters>\n",
                xml_escape(&stem.name)
            ));
            xml.push_str(&format!(
                "        <audioClip clipAutoCrossfade=\"true\" crossFadeHeadClipID=\"-1\" crossFadeTailClipID=\"-1\" endPoint=\"{}\" fileID=\"{idx}\" hue=\"180\" id=\"{track_id}\" name=\"{}\" offline=\"false\" select=\"false\" sourceInPoint=\"0\" sourceOutPoint=\"{}\" startPoint=\"0\" zOrder=\"0\"/>\n",
                stem.sample_count,
                xml_escape(&stem.name),
                stem.sample_count,
            ));
            xml.push_str("      </audioTrack>\n");
        }
        xml.push_str("    </tracks>\n");
        xml.push_str("    <files>\n");
        for (idx, stem) in ctx.stems.iter().enumerate() {
            xml.push_str(&format!(
                "      <file id=\"{idx}\" importerPrivateSettings=\"\" mediaHandler=\"AmioWav\" relativePath=\"{}\"/>\n",
                xml_escape(&stem.relative_path)
            ));
        }
        xml.push_str("    </files>\n");
        xml.push_str("  </session>\n");
        xml.push_str("</sesx>\n");

        let sesx_name = format!("{}.sesx", ctx.session_slug);
        written.push(write_asset(
            out_dir,
            &sesx_name,
            "audition_sesx",
            xml.as_bytes(),
        )?);
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// 2. Logic Pro adapter (Sample-accurate markers CSV + AU/ARA interchange JSON)
// ---------------------------------------------------------------------------

pub struct LogicProAdapter;

impl EditorInterchangeAdapter for LogicProAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::LogicPro
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        let mut written = Vec::new();

        let mut csv =
            String::from("Number,Name,StartTime,Duration,StartSample,LengthSamples,Kind,Comment\n");
        for (idx, m) in ctx.markers.iter().enumerate() {
            let start_sample = sec_to_samples(m.start_s, ctx.sample_rate);
            let len_samples = sec_to_samples(m.duration_s, ctx.sample_rate);
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                idx + 1,
                csv_escape(&m.name),
                format_hms_ms(m.start_s),
                format_hms_ms(m.duration_s),
                start_sample,
                len_samples,
                m.kind.label(),
                csv_escape(&m.comment),
            ));
        }
        written.push(write_asset(
            out_dir,
            "logic-markers.csv",
            "logic_markers_csv",
            csv.as_bytes(),
        )?);

        let manifest = serde_json::json!({
            "schema_version": 1,
            "format": "logic-pro-interchange",
            "host_target": "Logic Pro (AU / ARA2 / WAV Stem Import)",
            "session_title": ctx.session_title,
            "sample_rate": ctx.sample_rate,
            "bit_depth": ctx.bit_depth.bits(),
            "source_signature_note": ctx.source_signature_note,
            "original_audio_opened": false,
            "tracks": ctx.stems.iter().enumerate().map(|(i, s)| serde_json::json!({
                "track_index": i + 1,
                "name": s.name,
                "relative_wav_path": s.relative_path,
                "start_sample": 0,
                "length_samples": s.sample_count,
                "channels": 1,
                "sha256": s.sha256,
            })).collect::<Vec<_>>(),
            "markers": ctx.markers.iter().enumerate().map(|(i, m)| serde_json::json!({
                "number": i + 1,
                "name": m.name,
                "start_s": clamp_marker_seconds(m.start_s),
                "duration_s": clamp_marker_seconds(m.duration_s),
                "start_sample": sec_to_samples(m.start_s, ctx.sample_rate),
                "length_samples": sec_to_samples(m.duration_s, ctx.sample_rate),
                "kind": m.kind,
                "comment": m.comment,
            })).collect::<Vec<_>>(),
            "au_preset_state": ctx.engine_state,
        });
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
        written.push(write_asset(
            out_dir,
            "logic-interchange.json",
            "logic_interchange_json",
            &manifest_bytes,
        )?);
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// 3. Generic DAW / Audio Editor adapter (Standard CSV + interchange JSON)
// ---------------------------------------------------------------------------

pub struct GenericDawAdapter;

impl EditorInterchangeAdapter for GenericDawAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::GenericDaw
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        let mut written = Vec::new();

        let mut csv = String::from("Name,StartSec,DurationSec,StartSample,Kind,Comment\n");
        for m in ctx.markers {
            csv.push_str(&format!(
                "{},{:.6},{:.6},{},{},{}\n",
                csv_escape(&m.name),
                clamp_marker_seconds(m.start_s),
                clamp_marker_seconds(m.duration_s),
                sec_to_samples(m.start_s, ctx.sample_rate),
                m.kind.label(),
                csv_escape(&m.comment),
            ));
        }
        written.push(write_asset(
            out_dir,
            "markers.csv",
            "markers_csv",
            csv.as_bytes(),
        )?);

        let sanitized_markers: Vec<SessionMarker> = ctx
            .markers
            .iter()
            .map(|m| SessionMarker {
                name: m.name.clone(),
                start_s: clamp_marker_seconds(m.start_s),
                duration_s: clamp_marker_seconds(m.duration_s),
                kind: m.kind,
                comment: m.comment.clone(),
            })
            .collect();
        let manifest = serde_json::json!({
            "schema_version": 1,
            "format": "vectracraft-daw-interchange",
            "session_title": ctx.session_title,
            "sample_rate": ctx.sample_rate,
            "bit_depth": ctx.bit_depth.bits(),
            "source_signature_note": ctx.source_signature_note,
            "original_audio_opened": false,
            "stems": ctx.stems.iter().map(|s| serde_json::json!({
                "name": s.name,
                "slug": s.slug,
                "relative_path": s.relative_path,
                "channels": 1,
                "sample_count": s.sample_count,
                "sha256": s.sha256,
            })).collect::<Vec<_>>(),
            "markers": sanitized_markers,
            "engine_state": ctx.engine_state,
        });
        let bytes = serde_json::to_vec_pretty(&manifest)?;
        written.push(write_asset(
            out_dir,
            "daw-interchange.json",
            "daw_interchange_json",
            &bytes,
        )?);
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// 4. ArtCraft SoundCraft adapter (aligned with craft-scraft-format schema)
// ---------------------------------------------------------------------------

pub struct SoundCraftAdapter;

impl EditorInterchangeAdapter for SoundCraftAdapter {
    fn target(&self) -> EditorTarget {
        EditorTarget::SoundCraft
    }

    fn emit_editor_files(
        &self,
        out_dir: &Path,
        ctx: &InterchangeWriteContext<'_>,
    ) -> Result<Vec<WrittenAsset>> {
        // Aligned with `craft-scraft-format` (`Source`, `FileFormat::Wav`, `TrackKind::Audio`,
        // `MemoryLocation`, `MarkerKind::Marker` / `MarkerKind::Selection`, `Audio Files/` layout).
        let sources: Vec<serde_json::Value> = ctx
            .stems
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                serde_json::json!({
                    "id": idx + 1,
                    "name": s.name,
                    "path": s.relative_path,
                    "channels": 1,
                    "frames": s.sample_count,
                    "sample_rate": ctx.sample_rate,
                    "format": "Wav",
                    "sha256": s.sha256,
                })
            })
            .collect();

        let tracks: Vec<serde_json::Value> = ctx
            .stems
            .iter()
            .enumerate()
            .map(|(idx, s)| {
                serde_json::json!({
                    "id": idx + 1,
                    "name": s.name,
                    "kind": "Audio",
                    "channel_format": "Mono",
                    "clips": [{
                        "id": idx + 1,
                        "name": s.name,
                        "source_id": idx + 1,
                        "start": 0,
                        "end": s.sample_count,
                        "source_offset": 0,
                    }],
                })
            })
            .collect();

        let memory_locations: Vec<serde_json::Value> = ctx
            .markers
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                let start = sec_to_samples(m.start_s, ctx.sample_rate);
                let len = sec_to_samples(m.duration_s, ctx.sample_rate);
                let kind = if len > 0 { "Selection" } else { "Marker" };
                serde_json::json!({
                    "id": idx + 1,
                    "number": (idx + 1) as u32,
                    "name": m.name,
                    "kind": kind,
                    "start": start,
                    "end": start + len,
                    "comments": m.comment,
                    "ruler": 1,
                })
            })
            .collect();

        let doc = serde_json::json!({
            "schema_version": 1,
            "format": "soundcraft-interchange",
            "compatible_crate": "craft-scraft-format",
            "session_extension": "scraft",
            "name": ctx.session_title,
            "sample_rate": ctx.sample_rate,
            "bit_depth": ctx.bit_depth.bits(),
            "source_signature_note": ctx.source_signature_note,
            "original_audio_opened": false,
            "sources": sources,
            "tracks": tracks,
            "memory_locations": memory_locations,
            "vectracraft_engine_state": ctx.engine_state,
        });
        let bytes = serde_json::to_vec_pretty(&doc)?;
        let filename = format!("{}.scraft.json", ctx.session_slug);
        Ok(vec![write_asset(
            out_dir,
            &filename,
            "soundcraft_scraft_json",
            &bytes,
        )?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::AudioPipelineEngine;
    use std::f64::consts::TAU;

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_tone(rate: u32, hz: f64, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|i| (0.3 * (TAU * hz * i as f64 / f64::from(rate)).sin()) as f32)
            .collect()
    }

    #[test]
    fn all_editor_targets_export_valid_wavs_markers_and_engine_state() {
        let rate = 48_000_u32;
        let dry = test_tone(rate, 220.0, 2400);
        let final_take = test_tone(rate, 220.0, 2400);
        let mut engine = AudioPipelineEngine::new(rate).expect("engine init");
        engine.post_dry_config_mut().mic_enabled = true;
        let snapshot = engine.snapshot_state();

        let markers = vec![
            SessionMarker {
                name: "Note 01".into(),
                start_s: 0.01,
                duration_s: 0.02,
                kind: MarkerKind::Onset,
                comment: "A3 dry onset".into(),
            },
            SessionMarker {
                name: "Uncertain 01".into(),
                start_s: 0.035,
                duration_s: 0.0,
                kind: MarkerKind::UncertainFrame,
                comment: "Low confidence".into(),
            },
        ];

        let stems = vec![
            StemTrack {
                name: "Dry Take (Stage 1)",
                slug: "dry-take",
                samples: &dry,
            },
            StemTrack {
                name: "Final Take (Stages 3-5)",
                slug: "final-take",
                samples: &final_take,
            },
        ];

        let base_guard = TempDirGuard::new("vectracraft-daw-test");
        let base = base_guard.path();

        for target in EditorTarget::ALL {
            let out_dir = base.join(target.id());
            let req = InterchangeExportRequest {
                session_title: "Solo Guitar Test",
                sample_rate: rate,
                bit_depth: ExportBitDepth::Int24Tpdf,
                target,
                stems: &stems,
                markers: &markers,
                engine_state: Some(&snapshot),
                source_signature_note: Some("Solo guitar · Shure SM7 · 10x10x10 padded"),
            };
            let receipt = export_for_editor(&out_dir, &req).expect("interchange export");
            assert_eq!(receipt.target_id, target.id());
            assert_eq!(receipt.stem_count, 2);
            assert_eq!(receipt.marker_count, 2);
            assert!(!receipt.original_audio_opened);
            assert!(out_dir.join("interchange-receipt.json").is_file());
            let smf_raw = std::fs::read(out_dir.join("cues-markers.mid")).unwrap();
            assert!(smf_raw.starts_with(b"MThd"));
            let (smf_markers, smf_notes) =
                crate::report_export::inspect_smf_summary(&smf_raw).unwrap();
            assert_eq!(smf_markers, 2);
            assert_eq!(smf_notes, 1);

            // Verify EngineStateSnapshot round-trip from exported preset JSON.
            let state_raw = std::fs::read(out_dir.join("vectracraft-state.json")).unwrap();
            let mut restored = AudioPipelineEngine::new(rate).unwrap();
            restored.import_state_json(&state_raw).unwrap();
            assert!(restored.post_dry_config().mic_enabled);

            // Verify exported WAV files are readable lossless mono WAVs of exact length.
            let wav_rel = if target == EditorTarget::SoundCraft {
                "Audio Files/dry-take.wav"
            } else {
                "stems/dry-take.wav"
            };
            let reader = hound::WavReader::open(out_dir.join(wav_rel)).unwrap();
            assert_eq!(reader.spec().channels, 1);
            assert_eq!(reader.spec().sample_rate, rate);
            assert_eq!(reader.spec().bits_per_sample, 24);
            assert_eq!(reader.len() as usize, dry.len());

            // Verify target-specific artifacts exist and contain expected structure.
            match target {
                EditorTarget::AdobeAudition => {
                    let tsv =
                        std::fs::read_to_string(out_dir.join("audition-markers.csv")).unwrap();
                    assert!(
                        tsv.starts_with("Name\tStart\tDuration\tTime Format\tType\tDescription")
                    );
                    assert!(tsv.contains("Note 01"));
                    let sesx =
                        std::fs::read_to_string(out_dir.join("solo-guitar-test.sesx")).unwrap();
                    assert!(sesx.contains("<sesx version=\"1.9\">"));
                    assert!(sesx.contains("stems/dry-take.wav"));
                }
                EditorTarget::LogicPro => {
                    let csv = std::fs::read_to_string(out_dir.join("logic-markers.csv")).unwrap();
                    assert!(csv.contains("StartSample"));
                    assert!(csv.contains("Note 01"));
                    let manifest: serde_json::Value = serde_json::from_slice(
                        &std::fs::read(out_dir.join("logic-interchange.json")).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(manifest["format"], "logic-pro-interchange");
                    assert_eq!(manifest["tracks"].as_array().unwrap().len(), 2);
                }
                EditorTarget::GenericDaw => {
                    let csv = std::fs::read_to_string(out_dir.join("markers.csv")).unwrap();
                    assert!(csv.contains("StartSec"));
                    let manifest: serde_json::Value = serde_json::from_slice(
                        &std::fs::read(out_dir.join("daw-interchange.json")).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(manifest["stems"].as_array().unwrap().len(), 2);
                }
                EditorTarget::SoundCraft => {
                    let doc: serde_json::Value = serde_json::from_slice(
                        &std::fs::read(out_dir.join("solo-guitar-test.scraft.json")).unwrap(),
                    )
                    .unwrap();
                    assert_eq!(doc["compatible_crate"], "craft-scraft-format");
                    assert_eq!(doc["sources"][0]["format"], "Wav");
                    assert_eq!(doc["sources"][0]["path"], "Audio Files/dry-take.wav");
                    assert_eq!(doc["memory_locations"].as_array().unwrap().len(), 2);
                    assert_eq!(doc["memory_locations"][0]["kind"], "Selection");
                    assert_eq!(doc["memory_locations"][1]["kind"], "Marker");
                }
            }
        }

        drop(base_guard);
    }

    #[test]
    fn sanitizes_control_chars_xml_and_csv_formulas() {
        assert_eq!(xml_escape("<a&b>\x00\x07"), "&lt;a&amp;b&gt;");
        assert_eq!(csv_escape("=CMD()"), "'=CMD()");
        assert_eq!(csv_escape("+SUM(A1,A2)"), "\"'+SUM(A1,A2)\"");
        assert_eq!(csv_escape(" =CMD()"), "' =CMD()");
        assert_eq!(csv_escape("\t=SUM(A1)"), "'\t=SUM(A1)");
        assert_eq!(tsv_sanitize("=1+1\tbad\x00"), "'=1+1 bad");
        assert_eq!(tsv_sanitize("\t=CMD()"), "' =CMD()");
        assert_eq!(tsv_sanitize("  +HYPERLINK(\"x\")"), "'  +HYPERLINK(\"x\")");
        assert_eq!(
            sanitize_display_text("My\r\nTake\x00", "Fallback", 64),
            "My  Take"
        );
    }

    #[test]
    fn f08_existing_destination_export_preserves_bundle_on_directory_collision() {
        let rate = 48_000;
        let dry_a: Vec<f32> = (0..1024)
            .map(|i| 0.25 * (2.0 * std::f32::consts::PI * 220.0 * i as f32 / rate as f32).sin())
            .collect();
        let dry_b: Vec<f32> = (0..1024)
            .map(|i| 0.40 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin())
            .collect();
        let engine = AudioPipelineEngine::new(rate).unwrap();
        let snapshot = engine.snapshot_state();
        let markers = vec![SessionMarker {
            name: "Note 01".into(),
            start_s: 0.005,
            duration_s: 0.010,
            kind: MarkerKind::Onset,
            comment: "A3".into(),
        }];

        let base_guard = TempDirGuard::new("vectracraft-f08-dir-collision");
        let base = base_guard.path();
        let out_dir = base.join("bundle");

        // Export bundle A cleanly.
        let stems_a = vec![StemTrack {
            name: "Dry A",
            slug: "dry-take",
            samples: &dry_a,
        }];
        let req_a = InterchangeExportRequest {
            session_title: "Bundle A",
            sample_rate: rate,
            bit_depth: ExportBitDepth::Float32,
            target: EditorTarget::GenericDaw,
            stems: &stems_a,
            markers: &markers,
            engine_state: Some(&snapshot),
            source_signature_note: Some("Bundle A signature"),
        };
        export_for_editor(&out_dir, &req_a).expect("export bundle A");

        // Snapshot all files from bundle A except markers.csv (which we turn into a directory).
        let preserved_files = [
            "stems/dry-take.wav",
            "vectracraft-state.json",
            "daw-interchange.json",
            "interchange-receipt.json",
        ];
        let snapshots_a: Vec<(&str, Vec<u8>)> = preserved_files
            .iter()
            .map(|rel| (*rel, std::fs::read(out_dir.join(rel)).unwrap()))
            .collect();

        // Replace markers.csv with a directory so bundle B cannot overwrite it.
        std::fs::remove_file(out_dir.join("markers.csv")).unwrap();
        std::fs::create_dir(out_dir.join("markers.csv")).unwrap();

        let stems_b = vec![StemTrack {
            name: "Dry B",
            slug: "dry-take",
            samples: &dry_b,
        }];
        let req_b = InterchangeExportRequest {
            session_title: "Bundle B",
            sample_rate: rate,
            bit_depth: ExportBitDepth::Float32,
            target: EditorTarget::GenericDaw,
            stems: &stems_b,
            markers: &markers,
            engine_state: Some(&snapshot),
            source_signature_note: Some("Bundle B signature"),
        };
        let err = export_for_editor(&out_dir, &req_b)
            .expect_err("export B must fail when markers.csv is a directory");
        assert!(
            err.to_string().contains("markers.csv"),
            "unexpected error: {err}"
        );

        // Every existing file from bundle A and its receipt must remain byte-identical.
        for (rel, expected_bytes) in snapshots_a {
            let actual = std::fs::read(out_dir.join(rel)).unwrap();
            assert_eq!(
                actual, expected_bytes,
                "bundle A artifact '{rel}' was mutated after failed export B"
            );
        }
        assert!(out_dir.join("markers.csv").is_dir());

        drop(base_guard);
    }

    #[test]
    fn f08_transactional_commit_rolls_back_already_overwritten_files() {
        let base_guard = TempDirGuard::new("vectracraft-f08-mid-commit");
        let base = base_guard.path();
        let out_dir = base.join("out");
        let stage_dir = base.join("stage");
        let backup_dir = base.join("backup");
        std::fs::create_dir_all(out_dir.join("stems")).unwrap();
        std::fs::create_dir_all(stage_dir.join("stems")).unwrap();

        let original_wav = b"ORIGINAL-BUNDLE-A-WAV-BYTES".to_vec();
        let original_receipt = b"{\"session_title\":\"Bundle A\"}".to_vec();
        std::fs::write(out_dir.join("stems/dry-take.wav"), &original_wav).unwrap();
        std::fs::write(out_dir.join("interchange-receipt.json"), &original_receipt).unwrap();

        // Stage two valid files and reference a third missing file so commit fails mid-transaction.
        std::fs::write(
            stage_dir.join("stems/dry-take.wav"),
            b"OVERWRITTEN-BUNDLE-B-WAV-BYTES",
        )
        .unwrap();
        std::fs::write(stage_dir.join("new-extra.txt"), b"SHOULD-BE-REMOVED").unwrap();

        let rels = vec![
            "stems/dry-take.wav".to_string(),
            "new-extra.txt".to_string(),
            "missing-staged-file.csv".to_string(),
        ];
        let err = commit_staged_bundle(&stage_dir, &out_dir, &rels, &backup_dir)
            .expect_err("mid-commit missing staged file must fail");
        assert!(
            err.to_string().contains("missing-staged-file.csv"),
            "unexpected error: {err}"
        );

        assert_eq!(
            std::fs::read(out_dir.join("stems/dry-take.wav")).unwrap(),
            original_wav,
            "overwritten file must be rolled back byte-identically"
        );
        assert_eq!(
            std::fs::read(out_dir.join("interchange-receipt.json")).unwrap(),
            original_receipt,
            "untouched receipt must stay byte-identical"
        );
        assert!(
            !out_dir.join("new-extra.txt").exists(),
            "newly written file must be removed on rollback"
        );
        assert!(
            !backup_dir.exists(),
            "backup directory must be cleaned up after clean rollback"
        );

        drop(base_guard);
    }

    #[test]
    fn vector_stems_and_surgical_pin_markers_export_across_all_daw_targets() {
        use crate::book_priors::{AcousticHdrSolidPipeline, HdrSolidGradingControls, CATALOG_204};

        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..4_800)
            .map(|i| {
                let t = f64::from(i) / f64::from(rate);
                (0.32 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
                    + 0.14 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) as f32
            })
            .collect();
        let controls = HdrSolidGradingControls {
            max_waves_per_slice: 16,
            ..Default::default()
        };
        let cached = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &dry,
            rate,
            &CATALOG_204[0],
            &[],
            &controls,
        );
        let mut stems = vec![StemTrack {
            name: "Stage 1-2 Dry Regeneration",
            slug: "dry",
            samples: &dry,
        }];
        stems.extend(vector_stem_tracks_from_cached(&cached, true));
        assert_eq!(stems.len(), 6);

        let pins = vec![VectorRegionPin {
            pin_id: "pin-1".to_owned(),
            start_s: 0.020,
            end_s: 0.065,
            min_hz: Some(320.0),
            max_hz: Some(1_450.0),
            action: RegionFixAction::HealGlitch,
            pass_step: 3,
            strength: 0.72,
        }];
        let markers = markers_from_performance_and_pins(None, &pins);
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].kind, MarkerKind::SurgicalRegion);
        assert!(markers[0].name.contains("P3/8 Heal Glitch"));
        assert!(markers[0].comment.contains("320-1450 Hz"));

        let base_guard = TempDirGuard::new("vectracraft-daw-vector-pins");
        let base = base_guard.path();

        for target in EditorTarget::ALL {
            let out_dir = base.join(target.id());
            let req = InterchangeExportRequest {
                session_title: "Vector Stems & Pins",
                sample_rate: rate,
                bit_depth: ExportBitDepth::Float32,
                target,
                stems: &stems,
                markers: &markers,
                engine_state: None,
                source_signature_note: Some("vector_stems=5 pins=1"),
            };
            let receipt = export_for_editor(&out_dir, &req).expect("export vector stems + pins");
            assert_eq!(receipt.stem_count, 6);
            assert_eq!(receipt.marker_count, 1);
            let stem_rel = format!("{}/{}.wav", target.stem_subdir(), VECTOR_STEM_SLUGS[2]);
            assert!(out_dir.join(&stem_rel).is_file());
        }

        drop(base_guard);
    }

    #[test]
    fn non_finite_markers_serialize_safely_in_daw_adapters() {
        let base_guard = TempDirGuard::new("vectracraft-daw-nonfinite-markers");
        let base = base_guard.path();
        let stem = vec![0.1_f32; 256];
        let stems = [StemTrack {
            name: "Dry",
            slug: "dry",
            samples: &stem,
        }];
        let markers = [
            SessionMarker {
                name: "Inf Marker".to_owned(),
                start_s: f64::INFINITY,
                duration_s: f64::NEG_INFINITY,
                kind: MarkerKind::SurgicalRegion,
                comment: String::new(),
            },
            SessionMarker {
                name: "NaN Marker".to_owned(),
                start_s: f64::NAN,
                duration_s: f64::NAN,
                kind: MarkerKind::CuePoint,
                comment: String::new(),
            },
        ];
        for target in [
            EditorTarget::GenericDaw,
            EditorTarget::LogicPro,
            EditorTarget::AdobeAudition,
            EditorTarget::SoundCraft,
        ] {
            let out_dir = base.join(target.id());
            let req = InterchangeExportRequest {
                session_title: "NonFinite Check",
                sample_rate: 48_000,
                bit_depth: ExportBitDepth::Float32,
                target,
                stems: &stems,
                markers: &markers,
                engine_state: None,
                source_signature_note: None,
            };
            export_for_editor(&out_dir, &req).expect("export with clamped markers");
        }
        let csv = std::fs::read_to_string(base.join("daw/markers.csv")).expect("read csv");
        let rows: Vec<&str> = csv.lines().skip(1).collect();
        assert_eq!(rows.len(), 2);
        for row in rows {
            let cols: Vec<&str> = row.split(',').collect();
            assert_eq!(cols[1], "0.000000");
            assert_eq!(cols[2], "0.000000");
            assert_eq!(cols[3], "0");
        }
        let daw_json_str =
            std::fs::read_to_string(base.join("daw/daw-interchange.json")).expect("read daw json");
        let daw_json: serde_json::Value =
            serde_json::from_str(&daw_json_str).expect("parse daw json");
        let daw_markers: Vec<SessionMarker> =
            serde_json::from_value(daw_json["markers"].clone()).expect("deserialize daw markers");
        assert_eq!(daw_markers.len(), 2);
        for m in daw_markers {
            assert_eq!(m.start_s, 0.0);
            assert_eq!(m.duration_s, 0.0);
        }
        let sc_json_str =
            std::fs::read_to_string(base.join("soundcraft/nonfinite-check.scraft.json"))
                .expect("read soundcraft json");
        let sc_json: serde_json::Value =
            serde_json::from_str(&sc_json_str).expect("parse soundcraft json");
        let sc_locs = sc_json["memory_locations"]
            .as_array()
            .expect("soundcraft memory_locations array");
        assert_eq!(sc_locs.len(), 2);
        for loc in sc_locs {
            assert_eq!(loc["start"].as_u64(), Some(0));
            assert_eq!(loc["end"].as_u64(), Some(0));
        }
        let json_str = std::fs::read_to_string(base.join("logic/logic-interchange.json"))
            .expect("read logic json");
        let json: serde_json::Value = serde_json::from_str(&json_str).expect("parse logic json");
        let json_markers = json["markers"].as_array().expect("markers array");
        assert_eq!(json_markers.len(), 2);
        for m in json_markers {
            assert_eq!(m["start_s"].as_f64(), Some(0.0));
            assert_eq!(m["duration_s"].as_f64(), Some(0.0));
            assert_eq!(m["start_sample"].as_u64(), Some(0));
            assert_eq!(m["length_samples"].as_u64(), Some(0));
        }
        drop(base_guard);
    }
}
