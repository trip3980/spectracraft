// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Non-Destructive Multi-Thousand-File Batch Mirror, Consolidated `.vxpack` Catalog Vault,
//! and Six-Container (`WAV`, `BW64`, `FLAC`, `AIFF`, `M4A`, `MP3`) Crash-Safe Hybrid Engine.
//!
//! Built directly on headless pure-Rust `storytold/craft-libs` primitives (`craft-atomic`,
//! `craft-docpath`, `craft-naming`, `craft-media`, `craft-audio`, `craft-sniff`, `craft-zip`)
//! paired with `vx-codec` (`VCS1MSB1` multi-signal bundles, 4-band transducer streaming, and
//! 6-container Dual-Codec framing) and `rosetta_204_signature_bank` (`RSB2`):
//!
//! 1. **`BatchOutputMode::MirroredVectorFolder`**:
//!    - Walks thousands of nested source audio files (`.wav`, `.bw64`, `.flac`, `.aiff`, `.m4a`,
//!      `.mp3`, `.ogg`, `.opus`, `.qoa`, `.dsf`, `.dff`) strictly read-only (`O_RDONLY`, zero
//!      symlink loops, zero FIFO hangs, zero mutations to source bytes or timestamps).
//!    - Creates an independent shadow folder hierarchy preserving relative subfolders and exact
//!      file base names (`<SourceRoot>/Piano/C4_pp.wav` -> `<VectorMirrorRoot>/Piano/C4_pp.vcs1`),
//!      resolving same-folder multi-format stem collisions (`Kick.wav` + `Kick.mp3` or case-only
//!      `Kick.WAV` + `kick.wav`) via a permutation-invariant canonical priority bijection.
//!    - Writes every standalone vector file crash-safely via `craft_atomic::atomic_write` alongside
//!      an atomic root `vector_mirror_index.vcsidx.json` ledger supporting microsecond incremental
//!      resume across 50,000-file runs and automatic moved-folder relinking via
//!      `craft_docpath::links::{fingerprint, derive_remap}` + 24-bit audio `CRC-32`.
//! 2. **`BatchOutputMode::ConsolidatedVxpackVault`**:
//!    - Packs all extracted standalone vector streams plus `vector_mirror_index.vcsidx.json` into
//!      one pure-Rust `.vxpack` archive (`vx_codec::write_pkzip_store` + `craft_atomic::atomic_write`),
//!      avoiding ten thousand individual sidecar inodes while enabling $O(1)$ lookup by source
//!      relative path or 24-bit audio `CRC-32`.
//! 3. **`BatchOutputMode::AtomicHybridContainerAttach`**:
//!    - Attaches `VCS1MSB1` reversible multi-signal pockets across `.wav`, `.bw64`, `.flac`
//!      (reusing `RFC 9639` `PADDING` blocks with zero audio shift when available), `.aiff`,
//!      `.m4a`, and `.mp3` (`ID3v2.4` `PRIV` with per-frame `0xFF 0x00` unsynchronisation and
//!      Frame-0 `Xing`/`LAME` gapless preservation)—either into a separate hybrid copy folder or
//!      crash-safely in place via `craft_atomic::atomic_write`—paired with bit-exact pocket
//!      stripping (`strip_hybrid_pockets_from_tree`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use craft_atomic::{atomic_write, sweep_temp_files};
use craft_docpath::links::{fingerprint as docpath_fingerprint, FINGERPRINT_SPAN};
use craft_docpath::names::{safe_file_name, safe_file_stem};
use craft_naming::split_ext;
use craft_sniff::{identify as sniff_identify, Kind as SniffKind, HEAD as SNIFF_HEAD_BYTES};
use craft_zip::has_traversal_component;
use serde::{Deserialize, Serialize};
use vx_codec::{
    build_multi_signal_codec_bundle, crc32_ieee, fingerprint_stereo_pcm24_crc32,
    probe_any_dual_codec_container, write_pkzip_store, CodecImportIntentTag, DecodedVcs1Pocket,
    SIG_ARCHIVAL_SOURCE_BASELINE, SIG_BROADBAND_ATTACK_TRANSIENT, SIG_CLIPPED_CRESTS_RESTORED,
    SIG_DROPOUT_HOLES_BRIDGED, SIG_FOUR_SPEAKER_DRIVER_BANDS, SIG_PASSIVE_ROOM_HISS_PEELED,
    SIG_ROSETTA_204_SIGNATURE_BOUND, SIG_SUB_PLOSIVE_CONTAINED, SIG_UPWARD_BODY_LIFT_APPLIED,
    VCS1_MULTI_SIGNAL_MAGIC,
};
use vx_reperform::equal_depth_canvas::UniversalWav;
use vx_reperform::ingest_router::{
    execute_idempotent_engineer_audio_import, EngineerImportOptions, IngestPolicy,
    PriorCodecSignalState, UserImportIntent,
};

use crate::codec_and_library_autodiscovery::{
    decode_any_supported_audio_bytes, DEFAULT_INGEST_MAX_SAMPLES,
};
use crate::rosetta_204_signature_bank::{
    match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
    Rosetta204SignatureBank,
};

/// Canonical filename for the root bidirectional shadow-mirror & `.vxpack` vault index.
pub const VECTOR_MIRROR_INDEX_FILENAME: &str = "vector_mirror_index.vcsidx.json";

/// Schema version for `VectorMirrorCatalogIndex`.
pub const VECTOR_MIRROR_INDEX_SCHEMA_VERSION: u32 = 1;

/// Default directory recursion depth cap during large batch folder walks.
pub const DEFAULT_BATCH_MAX_DEPTH: usize = 16;

/// Default maximum audio file count processed in one batch invocation (`100,000` tracks).
pub const DEFAULT_BATCH_MAX_FILES: usize = 100_000;

/// Extension choice for standalone codec-free vector files in a mirrored shadow folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandaloneVectorExtension {
    /// `.vcs1` multi-signal wave-image & reversible 4-band / Rosetta envelope stream.
    Vcs1,
    /// `.scvec` standalone vector performance extension.
    Scvec,
}

impl StandaloneVectorExtension {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vcs1 => "vcs1",
            Self::Scvec => "scvec",
        }
    }
}

/// Non-destructive batch output mode across multi-thousand-file studio folders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatchOutputMode {
    /// Reads `<source_root>` strictly read-only and mirrors subfolders + identical file stems
    /// into `<mirror_root>/<rel_dir>/<stem>.<ext>` alongside `vector_mirror_index.vcsidx.json`.
    MirroredVectorFolder {
        mirror_root: PathBuf,
        extension: StandaloneVectorExtension,
    },
    /// Reads `<source_root>` strictly read-only and packs all standalone vector twins plus
    /// `vector_mirror_index.vcsidx.json` into a single consolidated `.vxpack` archive file.
    ConsolidatedVxpackVault { vault_path: PathBuf },
    /// Attaches `VCS1MSB1` Dual-Codec pockets onto `WAV`, `BW64`, `FLAC`, `AIFF`, `M4A`, and `MP3`
    /// files—either into `<copy_output_root>` (when `Some`, leaving `<source_root>` untouched)
    /// or crash-safely in place via `craft_atomic::atomic_write` (when `None`).
    AtomicHybridContainerAttach { copy_output_root: Option<PathBuf> },
}

/// Configuration for a non-destructive multi-thousand-file batch run.
#[derive(Clone, Debug)]
pub struct BatchMirrorConfig {
    pub source_root: PathBuf,
    pub output_mode: BatchOutputMode,
    pub import_intent: UserImportIntent,
    pub upward_body_lift_amount: f64,
    pub peel_passive_room_hiss: bool,
    pub auto_heal_faults: bool,
    pub incremental_resume: bool,
    pub max_depth: usize,
    pub max_files: usize,
}

impl BatchMirrorConfig {
    pub fn mirrored_folder_archival(source_root: PathBuf, mirror_root: PathBuf) -> Self {
        Self {
            source_root,
            output_mode: BatchOutputMode::MirroredVectorFolder {
                mirror_root,
                extension: StandaloneVectorExtension::Vcs1,
            },
            import_intent: UserImportIntent::PolyphonicFullTrack,
            upward_body_lift_amount: 0.0,
            peel_passive_room_hiss: false,
            auto_heal_faults: false,
            incremental_resume: true,
            max_depth: DEFAULT_BATCH_MAX_DEPTH,
            max_files: DEFAULT_BATCH_MAX_FILES,
        }
    }
}

/// One bidirectional entry inside `vector_mirror_index.vcsidx.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorMirrorCatalogRecord {
    pub source_rel_path: String,
    pub vector_rel_path: String,
    pub source_extension: String,
    pub source_size_bytes: u64,
    pub source_mtime_secs: u64,
    pub source_mtime_nanos: u32,
    pub head_tail_fingerprint_u64: u64,
    pub pcm24_crc32: u32,
    pub delivered_pcm24_crc32: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: usize,
    pub matched_rosetta_index: u16,
    pub matched_rosetta_id: String,
    pub vector_size_bytes: u64,
    pub vector_crc32: u32,
    pub collision_disambiguated: bool,
}

/// Complete serializable root catalog index written atomically to `vector_mirror_index.vcsidx.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorMirrorCatalogIndex {
    pub schema_version: u32,
    pub recorded_source_root: String,
    pub total_records: usize,
    pub records: Vec<VectorMirrorCatalogRecord>,
}

/// Summary telemetry returned after completing a batch mirror, vault, or hybrid-attach pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchMirrorRunReport {
    pub discovered_audio_files: usize,
    pub newly_processed_files: usize,
    pub incremental_skipped_files: usize,
    pub collision_disambiguated_files: usize,
    pub skipped_unsupported_or_refused: usize,
    pub flac_zero_shift_padding_reused: usize,
    pub total_source_bytes: u64,
    pub total_vector_or_pocket_bytes: u64,
    pub index_or_vault_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
struct DiscoveredSourceCandidate {
    abs_path: PathBuf,
    rel_slash: String,
    parent_rel_slash: String,
    file_name: String,
    raw_stem: String,
    lower_ext: String,
    size_bytes: u64,
    mtime_secs: u64,
    mtime_nanos: u32,
}

fn format_priority_rank(lower_ext: &str) -> u8 {
    match lower_ext {
        "wav" => 0,
        "bw64" | "rf64" => 1,
        "flac" => 2,
        "aiff" | "aif" | "aifc" => 3,
        "dsf" | "dff" => 4,
        "m4a" | "mp4" | "aac" => 5,
        "mp3" => 6,
        "ogg" | "oga" | "opus" => 7,
        "qoa" => 8,
        _ => 15,
    }
}

fn is_candidate_audio_extension(lower_ext: &str) -> bool {
    matches!(
        lower_ext,
        "wav"
            | "bw64"
            | "rf64"
            | "flac"
            | "aiff"
            | "aif"
            | "aifc"
            | "m4a"
            | "mp4"
            | "aac"
            | "mp3"
            | "ogg"
            | "oga"
            | "opus"
            | "qoa"
            | "dsf"
            | "dff"
    )
}

fn sniff_header_is_supported_audio(head: &[u8], lower_ext: &str) -> bool {
    if head.len() < 4 {
        return false;
    }
    if &head[0..4] == b"DSD "
        || &head[0..4] == b"FRM8"
        || &head[0..4] == b"BW64"
        || &head[0..4] == b"RF64"
        || &head[0..4] == b"qoaf"
    {
        return true;
    }
    if let Some(kind) = sniff_identify(head) {
        return matches!(
            kind,
            SniffKind::Wav
                | SniffKind::Flac
                | SniffKind::Aiff
                | SniffKind::Mp3
                | SniffKind::Ogg
                | SniffKind::Opus
                | SniffKind::M4a
                | SniffKind::Mp4
        );
    }
    if lower_ext == "mp3" && head[0] == 0xFF && (head[1] & 0xE0) == 0xE0 {
        return true;
    }
    is_candidate_audio_extension(lower_ext)
}

fn compute_1mib_head_tail_fingerprint(path: &Path, size_bytes: u64) -> Result<u64, String> {
    let mut f = File::open(path).map_err(|e| format!("read-only open {}: {e}", path.display()))?;
    let span = (FINGERPRINT_SPAN as u64).min(size_bytes) as usize;
    let mut head = vec![0_u8; span];
    f.read_exact(&mut head)
        .map_err(|e| format!("read head {}: {e}", path.display()))?;
    if size_bytes <= FINGERPRINT_SPAN as u64 {
        return Ok(docpath_fingerprint(size_bytes, &head, &head));
    }
    let tail_off = size_bytes.saturating_sub(FINGERPRINT_SPAN as u64);
    f.seek(SeekFrom::Start(tail_off))
        .map_err(|e| format!("seek tail {}: {e}", path.display()))?;
    let mut tail = vec![0_u8; FINGERPRINT_SPAN];
    f.read_exact(&mut tail)
        .map_err(|e| format!("read tail {}: {e}", path.display()))?;
    Ok(docpath_fingerprint(size_bytes, &head, &tail))
}

fn normalize_rel_slash(rel: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(os) => {
                let s = os.to_str()?;
                if s.is_empty() {
                    return None;
                }
                parts.push(s);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    let joined = parts.join("/");
    if has_traversal_component(&joined) {
        return None;
    }
    Some(joined)
}

fn sanitize_mirror_rel_dir(parent_rel_slash: &str) -> String {
    if parent_rel_slash.is_empty() {
        return String::new();
    }
    parent_rel_slash
        .split('/')
        .filter(|seg| !seg.is_empty())
        .map(|seg| safe_file_name(seg, "folder"))
        .collect::<Vec<_>>()
        .join("/")
}

fn collect_read_only_audio_candidates(
    source_root: &Path,
    skip_subtree: Option<&Path>,
    max_depth: usize,
    max_files: usize,
) -> Result<(Vec<DiscoveredSourceCandidate>, usize), String> {
    let mut out = Vec::new();
    let mut skipped_other = 0_usize;
    let mut stack: Vec<(PathBuf, usize)> = vec![(source_root.to_path_buf(), 0)];

    while let Some((dir, depth)) = stack.pop() {
        if let Some(skip) = skip_subtree {
            if dir == skip || dir.starts_with(skip) {
                continue;
            }
        }
        let entries = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            }
        };
        let mut dir_children = Vec::new();
        let mut file_children = Vec::new();

        for entry_res in entries {
            let Ok(entry) = entry_res else {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            };
            let path = entry.path();
            let Ok(sym_meta) = fs::symlink_metadata(&path) else {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            };
            if sym_meta.file_type().is_symlink() {
                continue;
            }
            if sym_meta.is_dir() {
                if depth < max_depth {
                    dir_children.push(path);
                }
            } else if sym_meta.is_file() {
                file_children.push((path, sym_meta));
            }
        }

        dir_children.sort();
        for sub in dir_children.into_iter().rev() {
            stack.push((sub, depth + 1));
        }

        file_children.sort_by(|a, b| a.0.cmp(&b.0));
        for (fpath, meta) in file_children {
            if out.len() >= max_files {
                return Ok((out, skipped_other));
            }
            let Some(fname_owned) = fpath
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned)
            else {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            };
            if fname_owned.starts_with('.') || fname_owned.ends_with(".tmp") {
                continue;
            }
            let (raw_stem_ref, ext_with_dot) = split_ext(&fname_owned);
            let raw_stem = raw_stem_ref.to_owned();
            let lower_ext = ext_with_dot.trim_start_matches('.').to_ascii_lowercase();
            if raw_stem.is_empty() || !is_candidate_audio_extension(&lower_ext) {
                continue;
            }
            let Ok(rel) = fpath.strip_prefix(source_root) else {
                continue;
            };
            let Some(rel_slash) = normalize_rel_slash(rel) else {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            };
            let parent_rel_slash = rel
                .parent()
                .and_then(normalize_rel_slash)
                .unwrap_or_default();

            let mut head_buf = [0_u8; SNIFF_HEAD_BYTES];
            let n_read = match File::open(&fpath).and_then(|mut hf| hf.read(&mut head_buf)) {
                Ok(n) => n,
                Err(_) => {
                    skipped_other = skipped_other.saturating_add(1);
                    continue;
                }
            };
            if !sniff_header_is_supported_audio(&head_buf[..n_read], &lower_ext) {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            }

            let (mtime_secs, mtime_nanos) = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or((0, 0), |d| (d.as_secs(), d.subsec_nanos()));

            out.push(DiscoveredSourceCandidate {
                abs_path: fpath,
                rel_slash,
                parent_rel_slash,
                file_name: fname_owned,
                raw_stem,
                lower_ext,
                size_bytes: meta.len(),
                mtime_secs,
                mtime_nanos,
            });
        }
    }

    Ok((out, skipped_other))
}

fn plan_deterministic_mirror_paths(
    candidates: &[DiscoveredSourceCandidate],
    vec_ext: StandaloneVectorExtension,
) -> Vec<(String, bool)> {
    let ext_dot = format!(".{}", vec_ext.as_str());
    let mut by_folder: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, c) in candidates.iter().enumerate() {
        by_folder
            .entry(c.parent_rel_slash.to_ascii_lowercase())
            .or_default()
            .push(idx);
    }

    let mut assigned = vec![(String::new(), false); candidates.len()];

    for indices in by_folder.values() {
        let mut sorted = indices.clone();
        sorted.sort_by(|&a, &b| {
            let ca = &candidates[a];
            let cb = &candidates[b];
            ca.raw_stem
                .to_ascii_lowercase()
                .cmp(&cb.raw_stem.to_ascii_lowercase())
                .then_with(|| {
                    format_priority_rank(&ca.lower_ext).cmp(&format_priority_rank(&cb.lower_ext))
                })
                .then_with(|| ca.file_name.cmp(&cb.file_name))
        });

        let mut taken_folded: BTreeSet<String> = BTreeSet::new();
        for &idx in &sorted {
            let cand = &candidates[idx];
            let clean_dir = sanitize_mirror_rel_dir(&cand.parent_rel_slash);
            let base_stem = safe_file_stem(&cand.raw_stem, &ext_dot);
            let primary_name = format!("{base_stem}{ext_dot}");
            let primary_fold = primary_name.to_ascii_lowercase();

            let (chosen_name, disambiguated) = if !taken_folded.contains(&primary_fold) {
                taken_folded.insert(primary_fold);
                (primary_name, false)
            } else {
                let ext_tag = format!("{}__{}", cand.raw_stem, cand.lower_ext);
                let second_stem = safe_file_stem(&ext_tag, &ext_dot);
                let second_name = format!("{second_stem}{ext_dot}");
                let second_fold = second_name.to_ascii_lowercase();
                if !taken_folded.contains(&second_fold) {
                    taken_folded.insert(second_fold);
                    (second_name, true)
                } else {
                    let h16 = (crc32_ieee(cand.rel_slash.as_bytes()) & 0xFFFF) as u16;
                    let third_tag = format!("{}__{}_{:04x}", cand.raw_stem, cand.lower_ext, h16);
                    let third_stem = safe_file_stem(&third_tag, &ext_dot);
                    let third_name = format!("{third_stem}{ext_dot}");
                    taken_folded.insert(third_name.to_ascii_lowercase());
                    (third_name, true)
                }
            };

            let rel_out = if clean_dir.is_empty() {
                chosen_name
            } else {
                format!("{clean_dir}/{chosen_name}")
            };
            assigned[idx] = (rel_out, disambiguated);
        }
    }

    assigned
}

fn vector_file_has_valid_magic(path: &Path) -> Option<(u64, u32)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 16 || bytes[0..8] != VCS1_MULTI_SIGNAL_MAGIC {
        return None;
    }
    Some((bytes.len() as u64, crc32_ieee(&bytes)))
}

fn load_existing_mirror_index(index_path: &Path) -> BTreeMap<String, VectorMirrorCatalogRecord> {
    let Ok(raw) = fs::read_to_string(index_path) else {
        return BTreeMap::new();
    };
    let Ok(parsed) = serde_json::from_str::<VectorMirrorCatalogIndex>(&raw) else {
        return BTreeMap::new();
    };
    if parsed.schema_version != VECTOR_MIRROR_INDEX_SCHEMA_VERSION {
        return BTreeMap::new();
    }
    parsed
        .records
        .into_iter()
        .map(|r| (r.source_rel_path.clone(), r))
        .collect()
}

fn to_codec_intent_tag(intent: UserImportIntent) -> CodecImportIntentTag {
    match intent {
        UserImportIntent::CatalogSampleZone => CodecImportIntentTag::CatalogSampleZone,
        UserImportIntent::SoloMicrophoneTake => CodecImportIntentTag::SoloMicrophoneTake,
        UserImportIntent::PolyphonicFullTrack => CodecImportIntentTag::PolyphonicFullTrack,
    }
}

/// Executes non-destructive multi-thousand-file batch processing across `<source_root>` into
/// either an identically named mirrored vector shadow folder, a single `.vxpack` catalog vault,
/// or crash-safe 6-container (`WAV/BW64/FLAC/AIFF/M4A/MP3`) hybrid Dual-Codec files.
pub fn run_non_destructive_batch_mirror(
    config: &BatchMirrorConfig,
    rosetta_bank: Option<&Rosetta204SignatureBank>,
) -> Result<BatchMirrorRunReport, String> {
    if !config.source_root.is_dir() {
        return Err(format!(
            "Source directory does not exist: {}",
            config.source_root.display()
        ));
    }

    let skip_subtree: Option<PathBuf> = match &config.output_mode {
        BatchOutputMode::MirroredVectorFolder { mirror_root, .. } => {
            if mirror_root == &config.source_root {
                return Err(
                    "MirroredVectorFolder destination must be a separate directory from source_root"
                        .to_owned(),
                );
            }
            fs::create_dir_all(mirror_root)
                .map_err(|e| format!("create mirror_root {}: {e}", mirror_root.display()))?;
            let _ = sweep_temp_files(mirror_root, Duration::from_secs(300));
            Some(mirror_root.clone())
        }
        BatchOutputMode::ConsolidatedVxpackVault { vault_path } => {
            if let Some(parent) = vault_path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("create vault dir {}: {e}", parent.display()))?;
                    let _ = sweep_temp_files(parent, Duration::from_secs(300));
                }
            }
            None
        }
        BatchOutputMode::AtomicHybridContainerAttach {
            copy_output_root: Some(out_root),
        } => {
            if out_root == &config.source_root {
                return Err(
                    "copy_output_root must differ from source_root (pass None for atomic in-place attach)"
                        .to_owned(),
                );
            }
            fs::create_dir_all(out_root)
                .map_err(|e| format!("create copy_output_root {}: {e}", out_root.display()))?;
            let _ = sweep_temp_files(out_root, Duration::from_secs(300));
            Some(out_root.clone())
        }
        BatchOutputMode::AtomicHybridContainerAttach {
            copy_output_root: None,
        } => {
            let _ = sweep_temp_files(&config.source_root, Duration::from_secs(300));
            None
        }
    };

    let owned_bank;
    let bank_ref = match rosetta_bank {
        Some(b) => b,
        None => {
            owned_bank = materialize_rosetta_204_signature_bank();
            &owned_bank
        }
    };

    let (candidates, mut skipped_other) = collect_read_only_audio_candidates(
        &config.source_root,
        skip_subtree.as_deref(),
        config.max_depth.max(1),
        config.max_files.max(1),
    )?;

    let vec_ext = match &config.output_mode {
        BatchOutputMode::MirroredVectorFolder { extension, .. } => *extension,
        _ => StandaloneVectorExtension::Vcs1,
    };
    let planned_paths = plan_deterministic_mirror_paths(&candidates, vec_ext);

    let prev_index = match &config.output_mode {
        BatchOutputMode::MirroredVectorFolder { mirror_root, .. } if config.incremental_resume => {
            load_existing_mirror_index(&mirror_root.join(VECTOR_MIRROR_INDEX_FILENAME))
        }
        _ => BTreeMap::new(),
    };

    let import_opts = EngineerImportOptions {
        intent: config.import_intent,
        upward_body_lift_amount: if config.upward_body_lift_amount.is_finite() {
            config.upward_body_lift_amount.clamp(0.0, 1.0)
        } else {
            0.0
        },
        peel_passive_room_hiss: config.peel_passive_room_hiss,
        repair_detected_faults: config.auto_heal_faults,
        clip_rail_threshold: 0.98,
        rosetta_sub_share_prior: None,
    };

    let mut records = Vec::with_capacity(candidates.len());
    let mut vault_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut newly_processed = 0_usize;
    let mut incremental_skipped = 0_usize;
    let mut collision_count = 0_usize;
    let mut flac_padding_reused_count = 0_usize;
    let mut total_src_bytes = 0_u64;
    let mut total_vec_bytes = 0_u64;

    for (cand, (vector_rel_path, disambiguated)) in candidates.iter().zip(planned_paths.iter()) {
        total_src_bytes = total_src_bytes.saturating_add(cand.size_bytes);
        if *disambiguated {
            collision_count = collision_count.saturating_add(1);
        }

        if let BatchOutputMode::MirroredVectorFolder { mirror_root, .. } = &config.output_mode {
            if config.incremental_resume {
                if let Some(prev) = prev_index.get(&cand.rel_slash) {
                    let target_abs = mirror_root.join(&prev.vector_rel_path);
                    if prev.vector_rel_path == *vector_rel_path
                        && prev.source_size_bytes == cand.size_bytes
                        && prev.source_mtime_secs == cand.mtime_secs
                        && prev.source_mtime_nanos == cand.mtime_nanos
                    {
                        if let Some((v_len, v_crc)) = vector_file_has_valid_magic(&target_abs) {
                            if v_len == prev.vector_size_bytes && v_crc == prev.vector_crc32 {
                                total_vec_bytes = total_vec_bytes.saturating_add(v_len);
                                incremental_skipped = incremental_skipped.saturating_add(1);
                                records.push(prev.clone());
                                continue;
                            }
                        }
                    }
                }
            }
        }

        let raw_bytes = match fs::read(&cand.abs_path) {
            Ok(b) => b,
            Err(_) => {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            }
        };
        let fp_u64 = compute_1mib_head_tail_fingerprint(&cand.abs_path, cand.size_bytes)
            .unwrap_or_else(|_| u64::from(crc32_ieee(&raw_bytes)));

        let decoded = match decode_any_supported_audio_bytes(
            &raw_bytes,
            Some(&cand.lower_ext),
            DEFAULT_INGEST_MAX_SAMPLES,
        ) {
            Ok(d) if d.frames > 0 && !d.planar_channels.is_empty() => d,
            _ => {
                skipped_other = skipped_other.saturating_add(1);
                continue;
            }
        };

        let clean_f32 = |x: f32| {
            if x.is_finite() && x.abs() >= 1.0e-15 {
                x
            } else {
                0.0
            }
        };
        let raw_l_f32: Vec<f32> = decoded.planar_channels[0]
            .iter()
            .map(|&x| clean_f32(x))
            .collect();
        let raw_r_f32: Vec<f32> = if decoded.planar_channels.len() > 1 {
            decoded.planar_channels[1]
                .iter()
                .map(|&x| clean_f32(x))
                .collect()
        } else {
            raw_l_f32.clone()
        };

        let prior_state = match &decoded.dual_codec_pocket {
            Some(DecodedVcs1Pocket::MultiSignalBundle(prev_b)) => {
                let raw_lift = f64::from(prev_b.ledger.upward_body_lift_amount);
                let raw_lufs = f64::from(prev_b.ledger.source_lufs);
                Some(PriorCodecSignalState {
                    already_upward_body_lift: if raw_lift.is_finite() {
                        raw_lift.clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                    already_peeled_room_hiss: (prev_b.ledger.signal_mask
                        & SIG_PASSIVE_ROOM_HISS_PEELED)
                        != 0,
                    already_healed_faults: (prev_b.ledger.signal_mask
                        & (SIG_DROPOUT_HOLES_BRIDGED
                            | SIG_CLIPPED_CRESTS_RESTORED
                            | SIG_SUB_PLOSIVE_CONTAINED))
                        != 0,
                    original_source_lufs: raw_lufs.is_finite().then_some(raw_lufs),
                })
            }
            _ => None,
        };

        let safe_sr = decoded.sample_rate.clamp(8_000, 384_000);
        let left_f64: Vec<f64> = raw_l_f32
            .iter()
            .map(|&x| if x.is_finite() { f64::from(x) } else { 0.0 })
            .collect();
        let right_f64: Vec<f64> = raw_r_f32
            .iter()
            .map(|&x| if x.is_finite() { f64::from(x) } else { 0.0 })
            .collect();
        let top_matches = match_top3_rosetta_204_signatures(&left_f64, safe_sr, bank_ref);
        let matched_id = top_matches
            .first()
            .map(|m| m.id)
            .unwrap_or(bank_ref.entries[0].id);
        let (best_idx, best_entry) = bank_ref
            .entries
            .iter()
            .enumerate()
            .find(|(_, e)| e.id == matched_id)
            .unwrap_or((0_usize, &bank_ref.entries[0]));

        let univ_wav = UniversalWav {
            channels: 2,
            sample_rate: safe_sr,
            bits_per_sample: 24,
            format_tag: 1,
            sub_format: 1,
            ch_data: vec![left_f64, right_f64],
        };

        let import_res = execute_idempotent_engineer_audio_import(
            &univ_wav,
            import_opts,
            prior_state,
            IngestPolicy::default(),
        );

        let clean_f64_to_f32 = |v: f64| {
            let f = v as f32;
            if f.is_finite() && f.abs() >= 1.0e-15 {
                f
            } else {
                0.0
            }
        };
        let healed_l_f32: Vec<f32> = import_res
            .healed_pre_lift_left
            .iter()
            .map(|&v| clean_f64_to_f32(v))
            .collect();
        let healed_r_f32: Vec<f32> = import_res
            .healed_pre_lift_right
            .iter()
            .map(|&v| clean_f64_to_f32(v))
            .collect();
        let carrier_l_f32: Vec<f32> = import_res.wav.ch_data[0]
            .iter()
            .map(|&v| clean_f64_to_f32(v))
            .collect();
        let carrier_r_f32: Vec<f32> = import_res
            .wav
            .ch_data
            .get(1)
            .unwrap_or(&import_res.wav.ch_data[0])
            .iter()
            .map(|&v| clean_f64_to_f32(v))
            .collect();

        let mut sig_mask = SIG_ARCHIVAL_SOURCE_BASELINE
            | SIG_FOUR_SPEAKER_DRIVER_BANDS
            | SIG_BROADBAND_ATTACK_TRANSIENT
            | SIG_ROSETTA_204_SIGNATURE_BOUND;
        if import_res.applied_upward_body_lift > 1.0e-4 {
            sig_mask |= SIG_UPWARD_BODY_LIFT_APPLIED;
        }
        if config.peel_passive_room_hiss {
            sig_mask |= SIG_PASSIVE_ROOM_HISS_PEELED;
        }
        if import_res.heal_summary.repaired_dropout_spans > 0 {
            sig_mask |= SIG_DROPOUT_HOLES_BRIDGED;
        }
        if import_res.heal_summary.declipped_plateaus > 0 {
            sig_mask |= SIG_CLIPPED_CRESTS_RESTORED;
        }
        if import_res.heal_summary.attenuated_sub_plosive_frames > 0 {
            sig_mask |= SIG_SUB_PLOSIVE_CONTAINED;
        }

        let bundle = build_multi_signal_codec_bundle(
            safe_sr,
            to_codec_intent_tag(config.import_intent),
            sig_mask,
            Some(best_idx as u16),
            Some(best_entry.wire_88_bytes),
            import_res.applied_upward_body_lift as f32,
            import_res.input_lufs as f32,
            import_res.output_lufs as f32,
            0.0,
            import_res
                .heal_summary
                .repaired_dropout_spans
                .min(u16::MAX as usize) as u16,
            import_res
                .heal_summary
                .declipped_plateaus
                .min(u16::MAX as usize) as u16,
            import_res
                .heal_summary
                .attenuated_sub_plosive_frames
                .min(u32::MAX as usize) as u32,
            &raw_l_f32,
            &raw_r_f32,
            &healed_l_f32,
            &healed_r_f32,
            &carrier_l_f32,
            &carrier_r_f32,
        );

        let src_pcm24_crc = fingerprint_stereo_pcm24_crc32(&raw_l_f32, &raw_r_f32);
        let delivered_crc = bundle.ledger.carrier_pcm_crc32;
        let vcs1_bytes = bundle.to_vcs1_bytes();
        let vcs1_crc = crc32_ieee(&vcs1_bytes);
        let vcs1_len = vcs1_bytes.len() as u64;

        match &config.output_mode {
            BatchOutputMode::MirroredVectorFolder { mirror_root, .. } => {
                let out_abs = mirror_root.join(vector_rel_path);
                if let Some(parent) = out_abs.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("create mirror subdir {}: {e}", parent.display()))?;
                }
                atomic_write(&out_abs, &vcs1_bytes)
                    .map_err(|e| format!("atomic_write {}: {e}", out_abs.display()))?;
                total_vec_bytes = total_vec_bytes.saturating_add(vcs1_len);
            }
            BatchOutputMode::ConsolidatedVxpackVault { .. } => {
                vault_entries.push((vector_rel_path.clone(), vcs1_bytes));
                total_vec_bytes = total_vec_bytes.saturating_add(vcs1_len);
            }
            BatchOutputMode::AtomicHybridContainerAttach { copy_output_root } => {
                let Ok((hybrid_bytes, pad_reused)) = attach_pocket_by_extension(
                    &cand.lower_ext,
                    &raw_bytes,
                    &carrier_l_f32,
                    &carrier_r_f32,
                    safe_sr,
                    &vcs1_bytes,
                ) else {
                    skipped_other = skipped_other.saturating_add(1);
                    continue;
                };
                if probe_any_dual_codec_container(&hybrid_bytes).is_none() {
                    return Err(format!(
                        "Pre-commit Dual-Codec CRC-32 self-check failed for {}",
                        cand.rel_slash
                    ));
                }
                if pad_reused {
                    flac_padding_reused_count = flac_padding_reused_count.saturating_add(1);
                }
                let dest_path = match copy_output_root {
                    Some(root_copy) => {
                        let p = root_copy.join(&cand.rel_slash);
                        if let Some(parent) = p.parent() {
                            fs::create_dir_all(parent).map_err(|e| {
                                format!("create hybrid copy dir {}: {e}", parent.display())
                            })?;
                        }
                        p
                    }
                    None => cand.abs_path.clone(),
                };
                atomic_write(&dest_path, &hybrid_bytes)
                    .map_err(|e| format!("atomic_write hybrid {}: {e}", dest_path.display()))?;
                total_vec_bytes = total_vec_bytes.saturating_add(vcs1_len);
            }
        }

        records.push(VectorMirrorCatalogRecord {
            source_rel_path: cand.rel_slash.clone(),
            vector_rel_path: vector_rel_path.clone(),
            source_extension: cand.lower_ext.clone(),
            source_size_bytes: cand.size_bytes,
            source_mtime_secs: cand.mtime_secs,
            source_mtime_nanos: cand.mtime_nanos,
            head_tail_fingerprint_u64: fp_u64,
            pcm24_crc32: src_pcm24_crc,
            delivered_pcm24_crc32: delivered_crc,
            sample_rate_hz: decoded.sample_rate,
            channels: decoded.channels,
            frame_count: decoded.frames,
            matched_rosetta_index: best_idx as u16,
            matched_rosetta_id: best_entry.id.to_owned(),
            vector_size_bytes: vcs1_len,
            vector_crc32: vcs1_crc,
            collision_disambiguated: *disambiguated,
        });
        newly_processed = newly_processed.saturating_add(1);
    }

    let catalog_index = VectorMirrorCatalogIndex {
        schema_version: VECTOR_MIRROR_INDEX_SCHEMA_VERSION,
        recorded_source_root: config.source_root.to_string_lossy().into_owned(),
        total_records: records.len(),
        records,
    };
    let index_json = serde_json::to_vec_pretty(&catalog_index)
        .map_err(|e| format!("serialize mirror index: {e}"))?;

    let final_index_or_vault = match &config.output_mode {
        BatchOutputMode::MirroredVectorFolder { mirror_root, .. } => {
            let idx_path = mirror_root.join(VECTOR_MIRROR_INDEX_FILENAME);
            atomic_write(&idx_path, &index_json)
                .map_err(|e| format!("atomic_write index {}: {e}", idx_path.display()))?;
            Some(idx_path)
        }
        BatchOutputMode::ConsolidatedVxpackVault { vault_path } => {
            let mut zip_refs: Vec<(&str, &[u8])> =
                Vec::with_capacity(vault_entries.len().saturating_add(1));
            zip_refs.push((VECTOR_MIRROR_INDEX_FILENAME, index_json.as_slice()));
            for (rel_name, payload) in &vault_entries {
                zip_refs.push((rel_name.as_str(), payload.as_slice()));
            }
            let archive_bytes = write_pkzip_store(&zip_refs);
            atomic_write(vault_path, &archive_bytes)
                .map_err(|e| format!("atomic_write .vxpack vault {}: {e}", vault_path.display()))?;
            Some(vault_path.clone())
        }
        BatchOutputMode::AtomicHybridContainerAttach {
            copy_output_root: Some(root_copy),
        } => {
            let idx_path = root_copy.join(VECTOR_MIRROR_INDEX_FILENAME);
            atomic_write(&idx_path, &index_json)
                .map_err(|e| format!("atomic_write hybrid index {}: {e}", idx_path.display()))?;
            Some(idx_path)
        }
        BatchOutputMode::AtomicHybridContainerAttach {
            copy_output_root: None,
        } => None,
    };

    Ok(BatchMirrorRunReport {
        discovered_audio_files: candidates.len(),
        newly_processed_files: newly_processed,
        incremental_skipped_files: incremental_skipped,
        collision_disambiguated_files: collision_count,
        skipped_unsupported_or_refused: skipped_other,
        flac_zero_shift_padding_reused: flac_padding_reused_count,
        total_source_bytes: total_src_bytes,
        total_vector_or_pocket_bytes: total_vec_bytes,
        index_or_vault_path: final_index_or_vault,
    })
}

#[path = "batch_mirror_lookup_and_hybrid_spoke.rs"]
mod batch_mirror_lookup_and_hybrid_spoke;
pub use batch_mirror_lookup_and_hybrid_spoke::*;

#[cfg(test)]
#[path = "non_destructive_batch_mirror_tests.rs"]
mod tests;
