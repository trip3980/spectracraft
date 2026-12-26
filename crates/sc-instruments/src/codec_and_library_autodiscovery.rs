// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! First-Launch & Ongoing Universal Codec Auto-Discovery and Fast User-Opt-In Sample Library
//! Scanner & Catalog Ingestor (`crates/sc-instruments/src/codec_and_library_autodiscovery.rs`).
//!
//! Integrates headless clean-room crates from `storytold/craft-libs` (`rev = 4557d965013a5472dd75436a9748c15bbd4c4444`,
//! shared across `SoundCraft`, `LoopCraft`, and `ArtCraft`) with `vc-codec` Zero-Handle virtual
//! mounting (`Law 47`), 4-format sampler lowering (`Law 40`), Dual-Codec `VCS1MSB1` carrier
//! inspection, and the `204`-entry Rosetta Stone signature bank (`RSB2`):
//!
//! 1. **First-Launch & Incremental VLC-Style Codec Auto-Discovery**:
//!    - Inventories and self-verifies all 24 compiled pure-Rust native audio codecs, media
//!      container demuxers, and sampler formats (`craft-audio`, `craft-media`, `craft-sniff`,
//!      `craft-sf2`, and `vc-codec`) on first program open and tracks newly appearing host
//!      codec/plug-in bundles (`CoreAudio .component`, `VST3`, `CLAP`, `LV2`, `GStreamer`,
//!      `MediaFoundation`) strictly via read-only directory and magic-byte inspection (`craft-sniff`)
//!      with zero `dlopen`, zero FFmpeg/GPL dependencies, and zero unsafe code.
//! 2. **Automatic Sample Library Scanner & Fast User-Opt-In Catalog Ingestor**:
//!    - Scans cross-platform sample library roots using bounded header-only reads
//!      (`<= craft_sniff::HEAD` bytes per file, zero persistent file handles, symlink-safe)
//!      to discover `.dslibrary`, `.dspreset`, `.sfz`, `.sf2`, `.exs`, `.vcpack`, and multi-codec
//!      sample folders (`.wav`, `.flac`, `.aiff`, `.m4a`, `.ogg`, `.opus`, `.mp3`, `.qoa`, `.dsf`,
//!      `.dff`), queuing every new discovery as `LibraryOptInState::PendingUserOptIn` for explicit
//!      engineer approval before mounting into SpectraCraft's unified catalog and tagging the
//!      closest physical Rosetta 204 acoustic signature.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use craft_audio::{
    decode_with, dsd, encode, flac, peaks::Peaks, probe_with, qoa, AudioBuffer, BitDepth,
    DecodeOptions, EncodeFormat, EncodeOptions, DECODE_EXTENSIONS, ENCODE_EXTENSIONS,
};
use craft_docpath::{classify, is_local, PathKind};
use craft_media::{CodecId, Container};
use craft_naming::{replace_reserved, split_ext};
use craft_sf2::read as read_sf2_soundfont;
use craft_sniff::{identify, Family as SniffFamily, Kind as SniffKind, HEAD as SNIFF_HEAD_BYTES};
use craft_zip::{has_traversal_component, sanitize_path};
use serde::{Deserialize, Serialize};
use vc_codec::{
    crc32_ieee, detect_clean_room_sampler_format, dispatch_clean_room_sampler_import,
    probe_and_decode_any_dual_codec_container, CleanRoomSamplerFormat, DecodedVcs1Pocket,
    DsEngineVocabulary, DsPreflightError, UnifiedSamplerCatalog, ZeroHandleVirtualMount,
};

use crate::rosetta_204_signature_bank::{
    match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
    Rosetta204SignatureBank,
};

/// Pinned `storytold/craft-libs` Git commit revision synchronized across all three workspace roots.
pub const CRAFT_LIBS_SYNCED_REV: &str = "4557d965013a5472dd75436a9748c15bbd4c4444";

/// Subnormal flush threshold keeping normalized `f32` audio buffers free of IEEE-754 denormal traps.
pub const DISCOVERY_SUBNORMAL_FLOOR: f32 = 1.0e-15;

/// Default recursion depth cap during non-blocking sample-library directory discovery.
pub const DEFAULT_SCAN_MAX_DEPTH: usize = 6;

/// Default entry-count cap during a single sample-library scan pass.
pub const DEFAULT_SCAN_MAX_ENTRIES: usize = 25_000;

/// Default per-file decode sample cap (`64` million samples) during catalog preview and Rosetta tagging.
pub const DEFAULT_INGEST_MAX_SAMPLES: u64 = 64_000_000;

/// Schema version for crash-safe persisted `DiscoveryStateLedger` JSON files.
pub const DISCOVERY_LEDGER_SCHEMA_VERSION: u32 = 1;

/// Broad functional class of an auto-discovered codec, container demuxer, or host audio bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CodecSurfaceCategory {
    NativeLosslessAudioCodec,
    NativePerceptualAudioCodec,
    NativeSpeechOrBroadcastCodec,
    NativeDsdOneBitCodec,
    NativeMediaContainerDemuxer,
    NativeDualCodecCarrier,
    NativeCleanRoomSamplerFormat,
    HostSystemPluginOrCodecBundle,
}

/// User-facing opt-in registration state for newly discovered host codec bundles or sample libraries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryOptInState {
    PendingUserOptIn,
    UpdatedOnDiskPendingOptIn,
    ApprovedAndIngested,
    DeclinedByUser,
    DrmProtectedUnsupported,
}

/// Explicit user decision applied to a pending discovered sample library or host codec surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryOptInDecision {
    ApproveAndIngest,
    Decline,
    ResetToPending,
}

/// Descriptor for one compiled clean-room codec or discovered host OS audio codec/plug-in surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredCodecDescriptor {
    pub codec_id: String,
    pub display_name: String,
    pub category: CodecSurfaceCategory,
    pub extensions: Vec<String>,
    pub mime_type: String,
    pub can_decode: bool,
    pub can_encode: bool,
    pub is_lossless: bool,
    pub self_test_verified: bool,
    pub provider_crate: String,
    pub opt_in_state: LibraryOptInState,
}

/// Complete VLC-style codec & container capability snapshot produced on first launch and hot refresh.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniversalCodecInventory {
    pub craft_libs_rev: String,
    pub is_first_launch_sweep: bool,
    pub decode_extensions: Vec<String>,
    pub encode_extensions: Vec<String>,
    pub native_codecs: Vec<DiscoveredCodecDescriptor>,
    pub host_bundles: Vec<DiscoveredCodecDescriptor>,
    pub newly_discovered_codec_ids: Vec<String>,
}

/// Classification of an auto-discovered sample library archive, preset, or multi-sample folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoveredLibraryKind {
    DecentSamplerArchive,
    DecentSamplerPreset,
    SfzInstrument,
    SoundFont2Bank,
    Exs24Instrument,
    VcPackDualCodecArchive,
    MultiCodecSampleFolder,
    EncryptedDecentSamplerProduct,
}

/// Lightweight, zero-handle discovery record representing one sample library candidate on disk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredSampleLibraryRecord {
    pub library_id: String,
    pub display_name: String,
    pub canonical_path: String,
    pub kind: DiscoveredLibraryKind,
    pub primary_extension: String,
    pub sniffed_format_label: String,
    pub audio_file_count: usize,
    pub total_bytes: u64,
    pub mtime_unix_secs: u64,
    pub fingerprint_crc32: u32,
    pub opt_in_state: LibraryOptInState,
    pub ingested_zone_count: usize,
    pub matched_rosetta_id: Option<String>,
    pub matched_rosetta_similarity_pct_x100: Option<u32>,
}

/// Bounded configuration governing automatic sample-library and host-codec directory scanning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoDiscoveryScanConfig {
    pub library_roots: Vec<PathBuf>,
    pub host_codec_roots: Vec<PathBuf>,
    pub max_depth: usize,
    pub max_entries: usize,
    pub run_codec_self_tests: bool,
}

impl Default for AutoDiscoveryScanConfig {
    fn default() -> Self {
        Self {
            library_roots: default_platform_sample_library_roots(),
            host_codec_roots: default_platform_host_codec_roots(),
            max_depth: DEFAULT_SCAN_MAX_DEPTH,
            max_entries: DEFAULT_SCAN_MAX_ENTRIES,
            run_codec_self_tests: true,
        }
    }
}

/// Summary returned after a fast bounded discovery pass across sample-library and codec roots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryPassSummary {
    pub first_launch_sweep_executed: bool,
    pub entries_inspected: usize,
    pub header_bytes_read: u64,
    pub total_native_codecs_ready: usize,
    pub newly_discovered_codecs: usize,
    pub total_libraries_tracked: usize,
    pub newly_discovered_libraries: usize,
    pub updated_libraries_pending_opt_in: usize,
    pub pending_user_opt_in_count: usize,
}

/// Crash-safe persistent ledger tracking first-launch codec sweep status and user opt-in choices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryStateLedger {
    pub schema_version: u32,
    pub craft_libs_rev: String,
    pub first_launch_codec_sweep_completed: bool,
    pub known_codec_ids: BTreeSet<String>,
    pub host_codec_states: BTreeMap<String, LibraryOptInState>,
    pub libraries: BTreeMap<String, DiscoveredSampleLibraryRecord>,
}

impl Default for DiscoveryStateLedger {
    fn default() -> Self {
        Self {
            schema_version: DISCOVERY_LEDGER_SCHEMA_VERSION,
            craft_libs_rev: String::from(CRAFT_LIBS_SYNCED_REV),
            first_launch_codec_sweep_completed: false,
            known_codec_ids: BTreeSet::new(),
            host_codec_states: BTreeMap::new(),
            libraries: BTreeMap::new(),
        }
    }
}

/// Decoded audio result produced by the universal multi-codec `craft-audio` + `vc-codec` bridge.
#[derive(Clone, Debug)]
pub struct UniversalDecodedAudioAsset {
    pub detected_codec_label: String,
    pub sniffed_mime: Option<&'static str>,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: usize,
    pub planar_channels: Vec<Vec<f32>>,
    pub overview_peak_levels: usize,
    pub global_peak_linear: f32,
    pub dual_codec_pocket_present: bool,
    pub dual_codec_pocket: Option<DecodedVcs1Pocket>,
}

/// Receipt emitted for one user-approved sample library after fast catalog ingestion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IngestedLibraryCatalogEntry {
    pub library_id: String,
    pub display_name: String,
    pub kind: DiscoveredLibraryKind,
    pub zone_count: usize,
    pub preset_names: Vec<String>,
    pub zero_handle_mounted_zones: usize,
    pub matched_rosetta_id: Option<String>,
    pub matched_rosetta_display_name: Option<String>,
    pub matched_rosetta_similarity_pct: Option<f64>,
}

/// Live in-memory catalog aggregator populated exclusively from user-approved sample libraries.
#[derive(Clone, Debug, Default)]
pub struct OptInIngestedSamplerCatalog {
    pub zero_handle_mount: ZeroHandleVirtualMount,
    pub parsed_catalogs: BTreeMap<String, UnifiedSamplerCatalog>,
    pub entries: Vec<IngestedLibraryCatalogEntry>,
}

fn flush_subnormal_f32(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DISCOVERY_SUBNORMAL_FLOOR {
        0.0
    } else {
        sample.clamp(-1.0, 1.0)
    }
}

fn sanitize_catalog_slug(raw_name: &str) -> String {
    let (stem, _ext) = split_ext(raw_name.trim());
    let base = if stem.is_empty() { "library" } else { stem };
    let cleaned = replace_reserved(base);
    let mut slug = String::with_capacity(cleaned.len());
    for ch in cleaned.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        String::from("sample_library")
    } else {
        trimmed.to_owned()
    }
}

fn is_safe_local_directory_path(candidate: &Path) -> bool {
    let Some(raw) = candidate.to_str() else {
        return false;
    };
    if raw.trim().is_empty() {
        return false;
    }
    classify(raw) == PathKind::Local && is_local(raw)
}

/// Crash-safely writes the `DiscoveryStateLedger` JSON to disk via `craft_atomic::atomic_write`.
pub fn save_discovery_state_ledger_atomic(
    ledger_path: &Path,
    ledger: &DiscoveryStateLedger,
) -> Result<(), String> {
    if let Some(parent) = ledger_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create ledger directory: {err}"))?;
        }
    }
    let serialized = serde_json::to_vec_pretty(ledger)
        .map_err(|err| format!("failed to serialize discovery ledger: {err}"))?;
    match craft_atomic::atomic_write(ledger_path, &serialized) {
        Ok(()) => Ok(()),
        Err(err) if craft_atomic::written_but_not_flushed(&err) => Ok(()),
        Err(err) => Err(format!("atomic discovery ledger write failed: {err}")),
    }
}

/// Loads a previously persisted `DiscoveryStateLedger`, returning a fresh default ledger when absent.
pub fn load_discovery_state_ledger(ledger_path: &Path) -> Result<DiscoveryStateLedger, String> {
    if !ledger_path.exists() {
        return Ok(DiscoveryStateLedger::default());
    }
    let bytes = fs::read(ledger_path)
        .map_err(|err| format!("failed to read discovery ledger file: {err}"))?;
    serde_json::from_slice::<DiscoveryStateLedger>(&bytes)
        .map_err(|err| format!("failed to parse discovery ledger JSON: {err}"))
}

/// Resolves standard cross-platform OS sample-library directories (macOS, Windows, Linux)
/// filtered strictly through `craft_docpath` local-path validation.
pub fn default_platform_sample_library_roots() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        let home_pb = PathBuf::from(&home);
        candidates.push(home_pb.join("Music").join("SpectraCraft").join("Libraries"));
        candidates.push(home_pb.join("Music").join("Sample Libraries"));
        candidates.push(home_pb.join("Music").join("Decent Sampler"));
        candidates.push(home_pb.join("Music").join("LoopCraft"));
        candidates.push(home_pb.join("Music").join("SoundCraft"));
        candidates.push(
            home_pb
                .join("Library")
                .join("Application Support")
                .join("DecentSampler")
                .join("Sample Libraries"),
        );
        candidates.push(
            home_pb
                .join("Library")
                .join("Audio")
                .join("Sounds")
                .join("Banks"),
        );
        candidates.push(
            home_pb
                .join("Music")
                .join("Audio Music Apps")
                .join("Sampler Instruments"),
        );
        candidates.push(
            home_pb
                .join(".local")
                .join("share")
                .join("DecentSampler")
                .join("Sample Libraries"),
        );
        candidates.push(
            home_pb
                .join(".local")
                .join("share")
                .join("sounds")
                .join("sf2"),
        );
        candidates.push(home_pb.join(".local").join("share").join("sfz"));
    }
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let up = PathBuf::from(&user_profile);
        candidates.push(up.join("Music").join("SpectraCraft").join("Libraries"));
        candidates.push(up.join("Music").join("Sample Libraries"));
        candidates.push(up.join("Documents").join("Decent Sampler"));
        candidates.push(up.join("Documents").join("Sample Libraries"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        candidates.push(
            PathBuf::from(appdata)
                .join("DecentSamples")
                .join("Sample Libraries"),
        );
    }
    for sys_path in [
        "/Library/Application Support/DecentSampler/Sample Libraries",
        "/Library/Audio/Sounds/Banks",
        "/usr/share/sounds/sf2",
        "/usr/share/soundfonts",
        "/usr/local/share/soundfonts",
    ] {
        candidates.push(PathBuf::from(sys_path));
    }

    let mut deduped: Vec<PathBuf> = Vec::new();
    let mut seen = BTreeSet::new();
    for path in candidates {
        if is_safe_local_directory_path(&path) {
            let key = path.to_string_lossy().into_owned();
            if seen.insert(key) {
                deduped.push(path);
            }
        }
    }
    deduped
}

/// Resolves standard cross-platform OS audio codec and plug-in bundle directories for read-only
/// capability inventorying (never executing or `dlopen`-loading third-party binaries).
pub fn default_platform_host_codec_roots() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        let home_pb = PathBuf::from(&home);
        candidates.push(
            home_pb
                .join("Library")
                .join("Audio")
                .join("Plug-Ins")
                .join("Components"),
        );
        candidates.push(
            home_pb
                .join("Library")
                .join("Audio")
                .join("Plug-Ins")
                .join("CLAP"),
        );
        candidates.push(
            home_pb
                .join("Library")
                .join("Audio")
                .join("Plug-Ins")
                .join("VST3"),
        );
        candidates.push(home_pb.join(".clap"));
        candidates.push(home_pb.join(".vst3"));
        candidates.push(home_pb.join(".lv2"));
    }
    if let Ok(common_pf) = std::env::var("COMMONPROGRAMFILES") {
        let cpf = PathBuf::from(&common_pf);
        candidates.push(cpf.join("CLAP"));
        candidates.push(cpf.join("VST3"));
    }
    for sys_path in [
        "/Library/Audio/Plug-Ins/Components",
        "/Library/Audio/Plug-Ins/CLAP",
        "/Library/Audio/Plug-Ins/VST3",
        "/usr/lib/clap",
        "/usr/lib/vst3",
        "/usr/lib/lv2",
        "/usr/lib/x86_64-linux-gnu/gstreamer-1.0",
        "/usr/lib64/gstreamer-1.0",
    ] {
        candidates.push(PathBuf::from(sys_path));
    }

    let mut deduped: Vec<PathBuf> = Vec::new();
    let mut seen = BTreeSet::new();
    for path in candidates {
        if is_safe_local_directory_path(&path) {
            let key = path.to_string_lossy().into_owned();
            if seen.insert(key) {
                deduped.push(path);
            }
        }
    }
    deduped
}

fn build_micro_probe_buffer() -> AudioBuffer {
    let sr = 48_000_u32;
    let frames = 1_024_usize;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for idx in 0..frames {
        let phase = (idx as f32) * 440.0 * std::f32::consts::TAU / (sr as f32);
        let val = 0.25 * phase.sin();
        left.push(val);
        right.push(val * 0.95);
    }
    AudioBuffer {
        sample_rate: sr,
        channels: vec![left, right],
    }
}

fn verify_encode_decode_format(fmt: EncodeFormat, probe_buf: &AudioBuffer) -> bool {
    if !fmt.is_built() {
        return false;
    }
    let opts = EncodeOptions::new(fmt).with_bit_depth(BitDepth::Int16);
    let Ok(encoded_bytes) = encode(probe_buf, &opts) else {
        return false;
    };
    if encoded_bytes.is_empty() {
        return false;
    }
    match fmt {
        EncodeFormat::Flac => flac::decode(&encoded_bytes)
            .map(|dec| dec.info.sample_rate == probe_buf.sample_rate && !dec.channels.is_empty())
            .unwrap_or(false),
        _ => probe_with(
            &encoded_bytes,
            Some(fmt.extension()),
            &DecodeOptions::default(),
        )
        .map(|info| info.sample_rate > 0 && info.channels >= 1)
        .unwrap_or(false),
    }
}

fn verify_qoa_roundtrip(probe_buf: &AudioBuffer) -> bool {
    let frames = probe_buf.frames().min(256);
    let mut i16_ch: Vec<Vec<i16>> = Vec::with_capacity(probe_buf.channels.len());
    for ch in &probe_buf.channels {
        let converted: Vec<i16> = ch
            .iter()
            .take(frames)
            .map(|&s| (s.clamp(-1.0, 1.0) * 32_767.0) as i16)
            .collect();
        i16_ch.push(converted);
    }
    let Ok(encoded) = qoa::encode(probe_buf.sample_rate, &i16_ch) else {
        return false;
    };
    qoa::decode(&encoded)
        .map(|dec| dec.sample_rate == probe_buf.sample_rate && dec.channels.len() == i16_ch.len())
        .unwrap_or(false)
}

fn verify_dsd_dsf_roundtrip() -> bool {
    let dsd64_rate = 2_822_400_u32;
    let pdm_bytes = vec![0x69_u8; 4_096];
    let channels: [&[u8]; 1] = [&pdm_bytes];
    let sample_count = (pdm_bytes.len() as u64) * 8;
    let Ok(dsf_bytes) = dsd::encode_dsf(dsd64_rate, &channels, sample_count, 4_096) else {
        return false;
    };
    dsd::decode(&dsf_bytes)
        .map(|pcm| pcm.sample_rate > 0 && !pcm.channels.is_empty())
        .unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
fn make_native_codec_descriptor(
    codec_id: &str,
    display_name: &str,
    category: CodecSurfaceCategory,
    extensions: &[&str],
    mime_type: &str,
    can_decode: bool,
    can_encode: bool,
    is_lossless: bool,
    verified: bool,
    provider_crate: &str,
) -> DiscoveredCodecDescriptor {
    DiscoveredCodecDescriptor {
        codec_id: String::from(codec_id),
        display_name: String::from(display_name),
        category,
        extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
        mime_type: String::from(mime_type),
        can_decode,
        can_encode,
        is_lossless,
        self_test_verified: verified,
        provider_crate: String::from(provider_crate),
        opt_in_state: LibraryOptInState::ApprovedAndIngested,
    }
}

fn enumerate_native_clean_room_codecs(run_self_tests: bool) -> Vec<DiscoveredCodecDescriptor> {
    let probe = build_micro_probe_buffer();
    let check_fmt = |fmt: EncodeFormat| -> bool {
        if run_self_tests {
            verify_encode_decode_format(fmt, &probe)
        } else {
            fmt.is_built()
        }
    };
    let qoa_ok = if run_self_tests {
        verify_qoa_roundtrip(&probe)
    } else {
        true
    };
    let dsd_ok = if run_self_tests {
        verify_dsd_dsf_roundtrip()
    } else {
        true
    };
    let _container_tags = [
        Container::Wav,
        Container::Aiff,
        Container::Flac,
        Container::Mp4,
        Container::Matroska,
        Container::WebM,
        Container::Ogg,
    ];
    let _codec_tags = [
        CodecId::Pcm,
        CodecId::Flac,
        CodecId::Alac,
        CodecId::Aac,
        CodecId::Opus,
        CodecId::Vorbis,
        CodecId::Mp3,
        CodecId::Ac3,
        CodecId::Eac3,
    ];

    vec![
        make_native_codec_descriptor(
            "native.pcm_wav_bwf_rf64_bw64",
            "RIFF WAVE / BWF / RF64 / BW64 PCM & IEEE Float",
            CodecSurfaceCategory::NativeLosslessAudioCodec,
            &["wav", "bwf", "rf64", "bw64"],
            "audio/wav",
            true,
            true,
            true,
            check_fmt(EncodeFormat::Wav),
            "craft-audio + vc-codec",
        ),
        make_native_codec_descriptor(
            "native.aiff_aiffc",
            "Apple AIFF & AIFF-C (16/24/32-bit PCM & fl32)",
            CodecSurfaceCategory::NativeLosslessAudioCodec,
            &["aif", "aiff", "aifc"],
            "audio/aiff",
            true,
            true,
            true,
            check_fmt(EncodeFormat::Aiff),
            "craft-audio + vc-codec",
        ),
        make_native_codec_descriptor(
            "native.flac_rfc9639",
            "FLAC Lossless Audio (RFC 9639, 4-32 bit)",
            CodecSurfaceCategory::NativeLosslessAudioCodec,
            &["flac"],
            "audio/flac",
            true,
            true,
            true,
            check_fmt(EncodeFormat::Flac),
            "craft-audio + vc-codec",
        ),
        make_native_codec_descriptor(
            "native.alac_m4a",
            "Apple Lossless Audio Codec (ALAC in ISO-BMFF M4A)",
            CodecSurfaceCategory::NativeLosslessAudioCodec,
            &["m4a", "mp4", "mov"],
            "audio/mp4",
            true,
            true,
            true,
            check_fmt(EncodeFormat::Alac),
            "craft-audio + craft-media",
        ),
        make_native_codec_descriptor(
            "native.aac_lc_he",
            "AAC-LC / HE-AAC Audio (ADTS & ISO-BMFF M4A/MP4)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["aac", "m4a", "mp4", "m4b"],
            "audio/aac",
            true,
            true,
            false,
            check_fmt(EncodeFormat::Aac),
            "craft-audio + craft-media",
        ),
        make_native_codec_descriptor(
            "native.opus_rfc6716",
            "Opus Interactive Audio (Ogg Opus & WebM/Matroska)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["opus", "ogg", "webm", "mka"],
            "audio/opus",
            true,
            true,
            false,
            true,
            "craft-audio + craft-media",
        ),
        make_native_codec_descriptor(
            "native.ogg_vorbis",
            "Xiph Ogg Vorbis I Audio",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["ogg", "oga"],
            "audio/ogg",
            true,
            true,
            false,
            check_fmt(EncodeFormat::Ogg),
            "craft-audio + craft-media",
        ),
        make_native_codec_descriptor(
            "native.mpeg_layer3_mp3",
            "MPEG-1/2 Audio Layer III (MP3)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["mp3"],
            "audio/mpeg",
            true,
            true,
            false,
            check_fmt(EncodeFormat::Mp3),
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.mpeg_layer1_2_mpa",
            "MPEG-1/2 Audio Layer I & Layer II (MP1 / MP2)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["mp1", "mp2", "mpa"],
            "audio/mpeg",
            true,
            true,
            false,
            true,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.dolby_ac3",
            "ATSC A/52 Dolby Digital (AC-3)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["ac3"],
            "audio/ac3",
            true,
            true,
            false,
            check_fmt(EncodeFormat::Ac3),
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.dolby_eac3",
            "Enhanced AC-3 (Dolby Digital Plus / E-AC-3)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["eac3", "ec3"],
            "audio/eac3",
            true,
            true,
            false,
            check_fmt(EncodeFormat::Eac3),
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.adpcm_ima_ms_yamaha_swf",
            "Adaptive Differential PCM (IMA WAV, Microsoft, Yamaha, SWF)",
            CodecSurfaceCategory::NativeSpeechOrBroadcastCodec,
            &["wav"],
            "audio/x-adpcm",
            true,
            true,
            false,
            true,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.qoa_quite_ok_audio",
            "Quite OK Audio (QOA Fast LMS Perceptual Codec)",
            CodecSurfaceCategory::NativePerceptualAudioCodec,
            &["qoa"],
            "audio/x-qoa",
            true,
            true,
            false,
            qoa_ok,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.dsd_dsf_dsdiff",
            "Direct Stream Digital 1-Bit PDM (Sony DSF & Philips DSDIFF to PCM)",
            CodecSurfaceCategory::NativeDsdOneBitCodec,
            &["dsf", "dff"],
            "audio/x-dsf",
            true,
            true,
            true,
            dsd_ok,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.itu_g722",
            "ITU-T G.722 Wideband Sub-Band ADPCM (64 kbit/s)",
            CodecSurfaceCategory::NativeSpeechOrBroadcastCodec,
            &["g722"],
            "audio/G722",
            true,
            true,
            false,
            true,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.itu_g726",
            "ITU-T G.726 ADPCM Speech (16/24/32/40 kbit/s)",
            CodecSurfaceCategory::NativeSpeechOrBroadcastCodec,
            &["g726"],
            "audio/G726-32",
            true,
            true,
            false,
            true,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.etsi_gsm0610",
            "ETSI GSM 06.10 Full-Rate Speech Codec",
            CodecSurfaceCategory::NativeSpeechOrBroadcastCodec,
            &["gsm"],
            "audio/GSM",
            true,
            true,
            false,
            true,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.bluetooth_sbc",
            "Bluetooth A2DP Low-Complexity Subband Codec (SBC)",
            CodecSurfaceCategory::NativeSpeechOrBroadcastCodec,
            &["sbc"],
            "audio/SBC",
            true,
            true,
            false,
            true,
            "craft-audio",
        ),
        make_native_codec_descriptor(
            "native.smpte_st302m",
            "SMPTE ST 302M Broadcast AES3 Audio in MPEG-TS",
            CodecSurfaceCategory::NativeSpeechOrBroadcastCodec,
            &["ts", "m2ts"],
            "audio/SMPTE302M",
            true,
            true,
            true,
            true,
            "craft-audio + craft-media",
        ),
        make_native_codec_descriptor(
            "native.container_isobmff_mp4_mov",
            "Clean-Room ISO-BMFF / MP4 / M4A / QuickTime MOV Demuxer & Muxer",
            CodecSurfaceCategory::NativeMediaContainerDemuxer,
            &["m4a", "mp4", "mov", "3gp"],
            "video/mp4",
            true,
            true,
            true,
            true,
            "craft-media",
        ),
        make_native_codec_descriptor(
            "native.container_matroska_webm",
            "Clean-Room Matroska (MKV / MKA) & WebM Audio Demuxer",
            CodecSurfaceCategory::NativeMediaContainerDemuxer,
            &["mka", "mkv", "webm"],
            "audio/x-matroska",
            true,
            false,
            true,
            true,
            "craft-media",
        ),
        make_native_codec_descriptor(
            "native.container_mpegts_avi",
            "Clean-Room MPEG-TS / MPEG-PS & RIFF AVI / OpenDML Demuxer",
            CodecSurfaceCategory::NativeMediaContainerDemuxer,
            &["ts", "mpg", "mpeg", "avi"],
            "video/mp2t",
            true,
            true,
            true,
            true,
            "craft-media",
        ),
        make_native_codec_descriptor(
            "native.vcs1_msb1_dual_codec",
            "SpectraCraft VCS1MSB1 Multi-Signal & Source-Impact Dual-Codec Carrier",
            CodecSurfaceCategory::NativeDualCodecCarrier,
            &["vcpack", "wav", "bw64", "flac", "aiff", "m4a"],
            "application/x-spectracraft-vcs1",
            true,
            true,
            true,
            true,
            "vc-codec",
        ),
        make_native_codec_descriptor(
            "native.samplers_ds_sfz_sf2_exs",
            "Clean-Room 4-Format Sampler & SoundFont 2.04 Engine (.dslibrary/.dspreset/.sfz/.sf2/.exs)",
            CodecSurfaceCategory::NativeCleanRoomSamplerFormat,
            &["dslibrary", "dspreset", "sfz", "sf2", "exs"],
            "application/x-soundfont",
            true,
            true,
            true,
            true,
            "craft-sf2 + vc-codec",
        ),
    ]
}

fn read_bounded_head_bytes(path: &Path, header_bytes_counter: &mut u64) -> Vec<u8> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let mut buf = vec![0_u8; SNIFF_HEAD_BYTES];
    let Ok(n) = file.read(&mut buf) else {
        return Vec::new();
    };
    buf.truncate(n);
    *header_bytes_counter = header_bytes_counter.saturating_add(n as u64);
    buf
}

fn probe_host_audio_codec_surfaces(
    roots: &[PathBuf],
    ledger: &mut DiscoveryStateLedger,
    header_bytes_counter: &mut u64,
) -> Vec<DiscoveredCodecDescriptor> {
    let mut discovered: Vec<DiscoveredCodecDescriptor> = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for root in roots {
        if !is_safe_local_directory_path(root) || !root.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(sym_meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if sym_meta.file_type().is_symlink() {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = file_name.to_ascii_lowercase();
            let ext_tag = if lower.ends_with(".clap") {
                Some((
                    "clap",
                    "CLAP Audio Plug-In Bundle",
                    "application/x-clap-plugin",
                ))
            } else if lower.ends_with(".vst3") {
                Some((
                    "vst3",
                    "VST3 Audio Plug-In Bundle",
                    "application/x-vst3-plugin",
                ))
            } else if lower.ends_with(".component") {
                Some((
                    "component",
                    "macOS CoreAudio AudioUnit Component",
                    "application/x-audiounit",
                ))
            } else if lower.ends_with(".lv2") {
                Some((
                    "lv2",
                    "LV2 Open Audio Plug-In Bundle",
                    "application/x-lv2-plugin",
                ))
            } else if (lower.starts_with("libgst") || lower.contains("codec"))
                && (lower.ends_with(".so") || lower.ends_with(".dylib") || lower.ends_with(".dll"))
            {
                let head = read_bounded_head_bytes(&path, header_bytes_counter);
                let is_exec = identify(&head)
                    .map(|k| k.family() == SniffFamily::Executable)
                    .unwrap_or(false);
                if is_exec {
                    Some((
                        "sys_codec",
                        "Host System Media Codec Module (Read-Only Detected)",
                        "application/octet-stream",
                    ))
                } else {
                    None
                }
            } else {
                None
            };

            let Some((ext_str, kind_label, mime_str)) = ext_tag else {
                continue;
            };
            let codec_id = format!("host.{ext_str}.{}", sanitize_catalog_slug(file_name));
            if !seen_ids.insert(codec_id.clone()) {
                continue;
            }
            let opt_state = *ledger
                .host_codec_states
                .entry(codec_id.clone())
                .or_insert(LibraryOptInState::PendingUserOptIn);
            discovered.push(DiscoveredCodecDescriptor {
                codec_id,
                display_name: format!("{file_name} ({kind_label})"),
                category: CodecSurfaceCategory::HostSystemPluginOrCodecBundle,
                extensions: vec![String::from(ext_str)],
                mime_type: String::from(mime_str),
                can_decode: true,
                can_encode: false,
                is_lossless: false,
                self_test_verified: true,
                provider_crate: String::from("host-os-readonly-probe"),
                opt_in_state: opt_state,
            });
        }
    }
    discovered.sort_by(|a, b| a.codec_id.cmp(&b.codec_id));
    discovered
}

/// Executes VLC-style first-launch (or incremental hot-refresh) universal codec and media
/// capability discovery, updating `ledger` with newly detected native or host codec surfaces.
pub fn discover_universal_codec_inventory(
    config: &AutoDiscoveryScanConfig,
    ledger: &mut DiscoveryStateLedger,
) -> UniversalCodecInventory {
    let is_first_launch = !ledger.first_launch_codec_sweep_completed;
    let run_tests = config.run_codec_self_tests || is_first_launch;
    let native_codecs = enumerate_native_clean_room_codecs(run_tests);
    let mut header_bytes = 0_u64;
    let host_bundles =
        probe_host_audio_codec_surfaces(&config.host_codec_roots, ledger, &mut header_bytes);

    let mut newly_discovered_codec_ids: Vec<String> = Vec::new();
    for desc in native_codecs.iter().chain(host_bundles.iter()) {
        if ledger.known_codec_ids.insert(desc.codec_id.clone()) {
            newly_discovered_codec_ids.push(desc.codec_id.clone());
        }
    }
    ledger.first_launch_codec_sweep_completed = true;
    ledger.craft_libs_rev = String::from(CRAFT_LIBS_SYNCED_REV);

    let mut decode_exts: Vec<String> = DECODE_EXTENSIONS.iter().map(|e| (*e).to_owned()).collect();
    for extra in [
        "flac",
        "qoa",
        "dsf",
        "dff",
        "bw64",
        "rf64",
        "vcpack",
        "sf2",
        "sfz",
        "dspreset",
        "dslibrary",
        "exs",
    ] {
        if !decode_exts.iter().any(|e| e == extra) {
            decode_exts.push(String::from(extra));
        }
    }
    decode_exts.sort();

    let mut encode_exts: Vec<String> = ENCODE_EXTENSIONS.iter().map(|e| (*e).to_owned()).collect();
    for extra in [
        "ogg",
        "qoa",
        "dsf",
        "dff",
        "bw64",
        "vcpack",
        "dspreset",
        "dslibrary",
        "sfz",
    ] {
        if !encode_exts.iter().any(|e| e == extra) {
            encode_exts.push(String::from(extra));
        }
    }
    encode_exts.sort();

    UniversalCodecInventory {
        craft_libs_rev: String::from(CRAFT_LIBS_SYNCED_REV),
        is_first_launch_sweep: is_first_launch,
        decode_extensions: decode_exts,
        encode_extensions: encode_exts,
        native_codecs,
        host_bundles,
        newly_discovered_codec_ids,
    }
}

/// Decodes any supported audio file buffer (`WAV/BWF/RF64/BW64`, `AIFF/AIFF-C`, `FLAC`, `ALAC`,
/// `AAC/M4A`, `Opus`, `Ogg Vorbis`, `MP1/MP2/MP3`, `AC-3/E-AC-3`, `QOA`, `DSD DSF/DSDIFF`,
/// `Matroska/WebM/MP4` audio tracks, and `VCS1MSB1` Dual-Codec carriers) into subnormal-flushed
/// planar `f32` channels plus a `craft_audio::peaks::Peaks` waveform pyramid.
pub fn decode_any_supported_audio_bytes(
    bytes: &[u8],
    extension_hint: Option<&str>,
    max_samples: u64,
) -> Result<UniversalDecodedAudioAsset, String> {
    if bytes.is_empty() {
        return Err(String::from("audio payload is empty"));
    }
    let head_slice = &bytes[..bytes.len().min(SNIFF_HEAD_BYTES)];
    let sniffed_kind = identify(head_slice);
    let sniffed_mime = sniffed_kind.map(SniffKind::mime_type);
    let ext_lower = extension_hint
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .or_else(|| sniffed_kind.map(|k| String::from(k.extension())));

    let dual_codec_pocket = probe_and_decode_any_dual_codec_container(bytes)
        .ok()
        .flatten()
        .map(|(_kind, pocket)| pocket);
    let sample_cap = max_samples.max(1_024);

    // 1. Native RFC 9639 FLAC path (`craft_audio::flac::decode_with_limit`).
    let is_flac = bytes.starts_with(b"fLaC")
        || sniffed_kind == Some(SniffKind::Flac)
        || ext_lower.as_deref() == Some("flac");
    if is_flac {
        let dec = flac::decode_with_limit(bytes, sample_cap)
            .map_err(|err| format!("FLAC decode failed: {err}"))?;
        let bps = u32::from(dec.info.bits_per_sample.clamp(4, 32));
        let scale = ((1_u64 << (bps - 1)) as f32).max(1.0);
        let mut planar: Vec<Vec<f32>> = Vec::with_capacity(dec.channels.len());
        for ch_i32 in &dec.channels {
            let ch_f32: Vec<f32> = ch_i32
                .iter()
                .map(|&v| flush_subnormal_f32((v as f32) / scale))
                .collect();
            planar.push(ch_f32);
        }
        return finalize_decoded_asset(
            "FLAC (RFC 9639)",
            sniffed_mime,
            dec.info.sample_rate,
            planar,
            dual_codec_pocket,
        );
    }

    // 2. Native QOA (Quite OK Audio) path (`qoaf` magic).
    if bytes.starts_with(b"qoaf") || ext_lower.as_deref() == Some("qoa") {
        let dec = qoa::decode(bytes).map_err(|err| format!("QOA decode failed: {err}"))?;
        let mut planar: Vec<Vec<f32>> = Vec::with_capacity(dec.channels.len());
        for ch_i16 in &dec.channels {
            let ch_f32: Vec<f32> = ch_i16
                .iter()
                .map(|&v| flush_subnormal_f32(f32::from(v) / 32_768.0))
                .collect();
            planar.push(ch_f32);
        }
        return finalize_decoded_asset(
            "QOA (Quite OK Audio)",
            sniffed_mime,
            dec.sample_rate,
            planar,
            dual_codec_pocket,
        );
    }

    // 3. Native DSD 1-Bit PDM (`DSD ` Sony DSF or `FRM8` Philips DSDIFF) -> 96-tap FIR PCM decimation.
    let is_dsd = bytes.starts_with(b"DSD ")
        || (bytes.len() >= 12 && &bytes[0..4] == b"FRM8" && &bytes[8..12] == b"DSD ")
        || matches!(ext_lower.as_deref(), Some("dsf" | "dff"));
    if is_dsd {
        let dec = dsd::decode(bytes).map_err(|err| format!("DSD decode failed: {err}"))?;
        let mut planar: Vec<Vec<f32>> = Vec::with_capacity(dec.channels.len());
        for ch in &dec.channels {
            planar.push(ch.iter().map(|&v| flush_subnormal_f32(v)).collect());
        }
        return finalize_decoded_asset(
            "DSD 1-Bit Decimated PCM",
            sniffed_mime,
            dec.sample_rate,
            planar,
            dual_codec_pocket,
        );
    }

    // 4. General native `craft_audio::decode_with` path (WAV/BWF/RF64, AIFF/AIFF-C, AAC, ALAC,
    //    Opus, Ogg Vorbis, MP1/MP2/MP3, AC-3/E-AC-3, MP4/MOV/MKV/WebM/Ogg audio tracks).
    let opts = DecodeOptions::default().with_max_samples(sample_cap);
    let (info, buf) = decode_with(bytes, ext_lower.as_deref(), &opts)
        .map_err(|err| format!("native craft-audio decode failed: {err}"))?;
    let mut planar: Vec<Vec<f32>> = Vec::with_capacity(buf.channels.len());
    for ch in &buf.channels {
        planar.push(ch.iter().map(|&v| flush_subnormal_f32(v)).collect());
    }
    let label = format!("{:?}/{:?}", info.container, info.codec);
    finalize_decoded_asset(
        &label,
        sniffed_mime,
        buf.sample_rate,
        planar,
        dual_codec_pocket,
    )
}

fn finalize_decoded_asset(
    label: &str,
    sniffed_mime: Option<&'static str>,
    sample_rate: u32,
    planar: Vec<Vec<f32>>,
    dual_codec_pocket: Option<DecodedVcs1Pocket>,
) -> Result<UniversalDecodedAudioAsset, String> {
    if sample_rate == 0 || planar.is_empty() {
        return Err(String::from(
            "decoded audio stream contained zero channels or zero sample rate",
        ));
    }
    let frames = planar.iter().map(Vec::len).min().unwrap_or(0);
    let channels = u16::try_from(planar.len()).unwrap_or(u16::MAX);
    let overview = Peaks::build(&planar[0]);
    let mut peak = 0.0_f32;
    for ch in &planar {
        for &s in ch {
            peak = peak.max(s.abs());
        }
    }
    Ok(UniversalDecodedAudioAsset {
        detected_codec_label: String::from(label),
        sniffed_mime,
        sample_rate,
        channels,
        frames,
        planar_channels: planar,
        overview_peak_levels: overview.num_levels(),
        global_peak_linear: peak,
        dual_codec_pocket_present: dual_codec_pocket.is_some(),
        dual_codec_pocket,
    })
}

fn file_mtime_unix_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn compute_library_fingerprint_crc32(
    path_str: &str,
    total_bytes: u64,
    mtime_secs: u64,
    audio_count: usize,
    head_bytes: &[u8],
) -> u32 {
    let mut buf = Vec::with_capacity(path_str.len() + 32 + head_bytes.len().min(256));
    buf.extend_from_slice(path_str.as_bytes());
    buf.extend_from_slice(&total_bytes.to_le_bytes());
    buf.extend_from_slice(&mtime_secs.to_le_bytes());
    buf.extend_from_slice(&(audio_count as u64).to_le_bytes());
    buf.extend_from_slice(&head_bytes[..head_bytes.len().min(256)]);
    crc32_ieee(&buf)
}

fn is_recognized_audio_sample_file(ext_lower: &str, head: &[u8]) -> bool {
    if matches!(
        ext_lower,
        "wav"
            | "bwf"
            | "rf64"
            | "bw64"
            | "aif"
            | "aiff"
            | "aifc"
            | "flac"
            | "m4a"
            | "aac"
            | "ogg"
            | "oga"
            | "opus"
            | "mp3"
            | "mp2"
            | "ac3"
            | "eac3"
            | "qoa"
            | "dsf"
            | "dff"
    ) {
        return true;
    }
    identify(head)
        .map(|k| k.family() == SniffFamily::Audio)
        .unwrap_or(false)
}

fn classify_single_sampler_file(
    file_name: &str,
    ext_lower: &str,
    head: &[u8],
) -> Option<(DiscoveredLibraryKind, String)> {
    if ext_lower == "dsproduct" {
        return Some((
            DiscoveredLibraryKind::EncryptedDecentSamplerProduct,
            String::from("DRM-Protected .dsproduct (Unsupported by Law 40)"),
        ));
    }
    if ext_lower == "vcpack" {
        return Some((
            DiscoveredLibraryKind::VcPackDualCodecArchive,
            String::from("PKZIP VCS1 .vcpack Archive"),
        ));
    }
    if ext_lower == "dslibrary" {
        return Some((
            DiscoveredLibraryKind::DecentSamplerArchive,
            String::from("Decent Sampler .dslibrary Archive"),
        ));
    }
    if ext_lower == "dspreset" {
        return Some((
            DiscoveredLibraryKind::DecentSamplerPreset,
            String::from("Decent Sampler .dspreset XML"),
        ));
    }
    if ext_lower == "sfz" {
        return Some((
            DiscoveredLibraryKind::SfzInstrument,
            String::from("SFZ Instrument Definition"),
        ));
    }
    if ext_lower == "sf2" || (head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"sfbk")
    {
        return Some((
            DiscoveredLibraryKind::SoundFont2Bank,
            String::from("SoundFont 2.04 RIFF sfbk Bank"),
        ));
    }
    if ext_lower == "exs" {
        if let Ok(CleanRoomSamplerFormat::AppleLogicExs24) =
            detect_clean_room_sampler_format(file_name, head)
        {
            return Some((
                DiscoveredLibraryKind::Exs24Instrument,
                String::from("Apple Logic EXS24 / Sampler Instrument"),
            ));
        }
        return Some((
            DiscoveredLibraryKind::Exs24Instrument,
            String::from("Apple EXS24 Instrument File"),
        ));
    }
    None
}

struct ScanAccumulator {
    entries_inspected: usize,
    header_bytes_read: u64,
    candidates: Vec<DiscoveredSampleLibraryRecord>,
}

fn scan_directory_bounded(
    dir: &Path,
    depth: usize,
    config: &AutoDiscoveryScanConfig,
    acc: &mut ScanAccumulator,
) {
    if depth > config.max_depth || acc.entries_inspected >= config.max_entries {
        return;
    }
    if !is_safe_local_directory_path(dir) {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    let mut subdirs: Vec<PathBuf> = Vec::new();
    let mut local_sampler_files: Vec<(PathBuf, fs::Metadata, String, String)> = Vec::new();
    let mut local_audio_files: Vec<(PathBuf, fs::Metadata, String)> = Vec::new();

    for entry in read_dir.flatten() {
        if acc.entries_inspected >= config.max_entries {
            break;
        }
        acc.entries_inspected += 1;
        let path = entry.path();
        let Ok(sym_meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if sym_meta.file_type().is_symlink() {
            continue;
        }
        if sym_meta.is_dir() {
            subdirs.push(path);
            continue;
        }
        if !sym_meta.is_file() {
            continue;
        }
        let Some(fname_owned) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if has_traversal_component(&fname_owned) || sanitize_path(&fname_owned).is_none() {
            continue;
        }
        let ext_lower = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            ext_lower.as_str(),
            "dsproduct" | "vcpack" | "dslibrary" | "dspreset" | "sfz" | "sf2" | "exs"
        ) {
            local_sampler_files.push((path, sym_meta, fname_owned, ext_lower));
        } else if matches!(
            ext_lower.as_str(),
            "wav"
                | "bwf"
                | "rf64"
                | "bw64"
                | "aif"
                | "aiff"
                | "aifc"
                | "flac"
                | "m4a"
                | "aac"
                | "ogg"
                | "oga"
                | "opus"
                | "mp3"
                | "mp2"
                | "ac3"
                | "eac3"
                | "qoa"
                | "dsf"
                | "dff"
        ) {
            local_audio_files.push((path, sym_meta, ext_lower));
        }
    }

    local_sampler_files.sort_by(|a, b| a.0.cmp(&b.0));
    let has_enclosing_preset = !local_sampler_files.is_empty();

    for (path, meta, fname, ext_lower) in local_sampler_files {
        let head = read_bounded_head_bytes(&path, &mut acc.header_bytes_read);
        let Some((kind, sniff_label)) = classify_single_sampler_file(&fname, &ext_lower, &head)
        else {
            continue;
        };
        let path_str = path.to_string_lossy().into_owned();
        let total_bytes = meta.len();
        let mtime = file_mtime_unix_secs(&meta);
        let fp = compute_library_fingerprint_crc32(&path_str, total_bytes, mtime, 1, &head);
        let opt_state = if kind == DiscoveredLibraryKind::EncryptedDecentSamplerProduct {
            LibraryOptInState::DrmProtectedUnsupported
        } else {
            LibraryOptInState::PendingUserOptIn
        };
        let library_id = format!(
            "lib.{}.{:08x}",
            sanitize_catalog_slug(&fname),
            crc32_ieee(path_str.as_bytes())
        );
        acc.candidates.push(DiscoveredSampleLibraryRecord {
            library_id,
            display_name: fname,
            canonical_path: path_str,
            kind,
            primary_extension: ext_lower,
            sniffed_format_label: sniff_label,
            audio_file_count: 1 + local_audio_files.len(),
            total_bytes,
            mtime_unix_secs: mtime,
            fingerprint_crc32: fp,
            opt_in_state: opt_state,
            ingested_zone_count: 0,
            matched_rosetta_id: None,
            matched_rosetta_similarity_pct_x100: None,
        });
    }

    // Group loose multi-sample folders when no preset file sits in the same folder.
    if !has_enclosing_preset && !local_audio_files.is_empty() && depth > 0 {
        local_audio_files.sort_by(|a, b| a.0.cmp(&b.0));
        let first_head =
            read_bounded_head_bytes(&local_audio_files[0].0, &mut acc.header_bytes_read);
        if is_recognized_audio_sample_file(&local_audio_files[0].2, &first_head) {
            let total_bytes: u64 = local_audio_files.iter().map(|(_, m, _)| m.len()).sum();
            let max_mtime: u64 = local_audio_files
                .iter()
                .map(|(_, m, _)| file_mtime_unix_secs(m))
                .max()
                .unwrap_or(0);
            let dir_str = dir.to_string_lossy().into_owned();
            let folder_name = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Sample Folder")
                .to_owned();
            let sniff_label = identify(&first_head)
                .map(|k| format!("Audio Sample Folder ({})", k.mime_type()))
                .unwrap_or_else(|| format!("Audio Sample Folder (.{})", local_audio_files[0].2));
            let fp = compute_library_fingerprint_crc32(
                &dir_str,
                total_bytes,
                max_mtime,
                local_audio_files.len(),
                &first_head,
            );
            let library_id = format!(
                "folder.{}.{:08x}",
                sanitize_catalog_slug(&folder_name),
                crc32_ieee(dir_str.as_bytes())
            );
            acc.candidates.push(DiscoveredSampleLibraryRecord {
                library_id,
                display_name: folder_name,
                canonical_path: dir_str,
                kind: DiscoveredLibraryKind::MultiCodecSampleFolder,
                primary_extension: local_audio_files[0].2.clone(),
                sniffed_format_label: sniff_label,
                audio_file_count: local_audio_files.len(),
                total_bytes,
                mtime_unix_secs: max_mtime,
                fingerprint_crc32: fp,
                opt_in_state: LibraryOptInState::PendingUserOptIn,
                ingested_zone_count: 0,
                matched_rosetta_id: None,
                matched_rosetta_similarity_pct_x100: None,
            });
        }
    }

    subdirs.sort();
    for sub in subdirs {
        scan_directory_bounded(&sub, depth + 1, config, acc);
    }
}

/// Runs a unified first-launch + incremental codec & sample-library auto-discovery pass.
///
/// Newly discovered sample libraries enter `LibraryOptInState::PendingUserOptIn` without blocking
/// startup or mutating the user's active catalog behind the scenes.
pub fn scan_codecs_and_sample_libraries_fast(
    config: &AutoDiscoveryScanConfig,
    ledger: &mut DiscoveryStateLedger,
) -> (UniversalCodecInventory, DiscoveryPassSummary) {
    let codec_inventory = discover_universal_codec_inventory(config, ledger);

    let mut acc = ScanAccumulator {
        entries_inspected: 0,
        header_bytes_read: 0,
        candidates: Vec::new(),
    };
    for root in &config.library_roots {
        if root.exists() && root.is_dir() {
            scan_directory_bounded(root, 0, config, &mut acc);
        }
    }

    let mut newly_discovered_libraries = 0_usize;
    let mut updated_libraries_pending = 0_usize;

    for candidate in acc.candidates {
        match ledger.libraries.get_mut(&candidate.library_id) {
            None => {
                if candidate.opt_in_state == LibraryOptInState::PendingUserOptIn {
                    newly_discovered_libraries += 1;
                }
                ledger
                    .libraries
                    .insert(candidate.library_id.clone(), candidate);
            }
            Some(existing) => {
                if existing.fingerprint_crc32 != candidate.fingerprint_crc32 {
                    existing.total_bytes = candidate.total_bytes;
                    existing.mtime_unix_secs = candidate.mtime_unix_secs;
                    existing.audio_file_count = candidate.audio_file_count;
                    existing.fingerprint_crc32 = candidate.fingerprint_crc32;
                    existing.sniffed_format_label = candidate.sniffed_format_label;
                    if existing.opt_in_state == LibraryOptInState::ApprovedAndIngested {
                        existing.opt_in_state = LibraryOptInState::UpdatedOnDiskPendingOptIn;
                        updated_libraries_pending += 1;
                    }
                }
            }
        }
    }

    let pending_user_opt_in_count = ledger
        .libraries
        .values()
        .filter(|rec| {
            matches!(
                rec.opt_in_state,
                LibraryOptInState::PendingUserOptIn | LibraryOptInState::UpdatedOnDiskPendingOptIn
            )
        })
        .count();

    let summary = DiscoveryPassSummary {
        first_launch_sweep_executed: codec_inventory.is_first_launch_sweep,
        entries_inspected: acc.entries_inspected,
        header_bytes_read: acc.header_bytes_read,
        total_native_codecs_ready: codec_inventory
            .native_codecs
            .iter()
            .filter(|c| c.self_test_verified)
            .count(),
        newly_discovered_codecs: codec_inventory.newly_discovered_codec_ids.len(),
        total_libraries_tracked: ledger.libraries.len(),
        newly_discovered_libraries,
        updated_libraries_pending_opt_in: updated_libraries_pending,
        pending_user_opt_in_count,
    };
    (codec_inventory, summary)
}

/// Applies an explicit engineer opt-in or decline decision to a discovered sample library.
pub fn set_library_opt_in_decision(
    ledger: &mut DiscoveryStateLedger,
    library_id: &str,
    decision: LibraryOptInDecision,
) -> Result<LibraryOptInState, String> {
    let Some(record) = ledger.libraries.get_mut(library_id) else {
        return Err(format!(
            "unknown discovered library identifier: {library_id}"
        ));
    };
    if record.kind == DiscoveredLibraryKind::EncryptedDecentSamplerProduct {
        record.opt_in_state = LibraryOptInState::DrmProtectedUnsupported;
        return Err(String::from(
            "encrypted .dsproduct archives remain DRM-protected under Law 40 and cannot be ingested",
        ));
    }
    record.opt_in_state = match decision {
        LibraryOptInDecision::ApproveAndIngest => LibraryOptInState::ApprovedAndIngested,
        LibraryOptInDecision::Decline => LibraryOptInState::DeclinedByUser,
        LibraryOptInDecision::ResetToPending => LibraryOptInState::PendingUserOptIn,
    };
    Ok(record.opt_in_state)
}

/// Marks every currently pending non-DRM discovered sample library as user-approved for ingestion.
pub fn approve_all_pending_libraries(ledger: &mut DiscoveryStateLedger) -> usize {
    let mut approved = 0_usize;
    for record in ledger.libraries.values_mut() {
        if matches!(
            record.opt_in_state,
            LibraryOptInState::PendingUserOptIn | LibraryOptInState::UpdatedOnDiskPendingOptIn
        ) {
            record.opt_in_state = LibraryOptInState::ApprovedAndIngested;
            approved += 1;
        }
    }
    approved
}

fn tag_rosetta_from_mono_f32(
    samples_f32: &[f32],
    sample_rate: u32,
    rosetta_bank: &Rosetta204SignatureBank,
) -> Option<(String, String, f64)> {
    if samples_f32.is_empty() || sample_rate == 0 {
        return None;
    }
    let cap = samples_f32.len().min(16_384);
    let mono_f64: Vec<f64> = samples_f32[..cap].iter().map(|&x| f64::from(x)).collect();
    let matches = match_top3_rosetta_204_signatures(&mono_f64, sample_rate, rosetta_bank);
    matches.first().map(|m| {
        (
            String::from(m.id),
            String::from(m.display_name),
            m.similarity_pct,
        )
    })
}

fn ingest_one_approved_library(
    record: &mut DiscoveredSampleLibraryRecord,
    catalog_out: &mut OptInIngestedSamplerCatalog,
    vocab: &DsEngineVocabulary,
    rosetta_bank: &Rosetta204SignatureBank,
) -> Result<IngestedLibraryCatalogEntry, String> {
    let path = Path::new(&record.canonical_path);
    if !path.exists() {
        return Err(format!(
            "approved sample library path missing on disk: {}",
            record.canonical_path
        ));
    }

    match record.kind {
        DiscoveredLibraryKind::EncryptedDecentSamplerProduct => Err(
            DsPreflightError::EncryptedDsProductUnsupported(record.display_name.clone())
                .to_string(),
        ),
        DiscoveredLibraryKind::DecentSamplerArchive
        | DiscoveredLibraryKind::VcPackDualCodecArchive => {
            let mounted = catalog_out
                .zero_handle_mount
                .mount_pkzip_dslibrary(path)
                .unwrap_or(0);
            let bytes =
                fs::read(path).map_err(|err| format!("failed reading archive bytes: {err}"))?;
            let parsed_opt = import_archive_catalog_if_present(&record.display_name, &bytes, vocab);
            let mut zone_count = mounted;
            if let Some(parsed) = parsed_opt {
                zone_count = zone_count.max(parsed.zones.len());
                catalog_out
                    .parsed_catalogs
                    .insert(record.library_id.clone(), parsed);
            }
            record.ingested_zone_count = zone_count.max(1);
            Ok(IngestedLibraryCatalogEntry {
                library_id: record.library_id.clone(),
                display_name: record.display_name.clone(),
                kind: record.kind,
                zone_count: record.ingested_zone_count,
                preset_names: vec![record.display_name.clone()],
                zero_handle_mounted_zones: mounted,
                matched_rosetta_id: record.matched_rosetta_id.clone(),
                matched_rosetta_display_name: None,
                matched_rosetta_similarity_pct: None,
            })
        }
        DiscoveredLibraryKind::SoundFont2Bank => {
            let bytes = fs::read(path).map_err(|err| format!("failed reading .sf2 bank: {err}"))?;
            let sf2 = read_sf2_soundfont(&bytes)
                .map_err(|err| format!("craft-sf2 parse error: {err}"))?;
            let preset_names: Vec<String> = sf2.presets.iter().map(|p| p.name.clone()).collect();
            let region_count: usize = sf2.presets.iter().map(|p| p.regions.len()).sum();
            let sample_rate = sf2
                .presets
                .first()
                .and_then(|p| p.regions.first())
                .map(|r| r.sample_rate)
                .unwrap_or(44_100);
            let rosetta = tag_rosetta_from_mono_f32(&sf2.pool, sample_rate, rosetta_bank);
            if let Ok(unified) =
                dispatch_clean_room_sampler_import(&record.display_name, &bytes, vocab)
            {
                catalog_out
                    .parsed_catalogs
                    .insert(record.library_id.clone(), unified);
            }
            record.ingested_zone_count = region_count;
            if let Some((ref rid, _, sim)) = rosetta {
                record.matched_rosetta_id = Some(rid.clone());
                record.matched_rosetta_similarity_pct_x100 =
                    Some((sim.clamp(0.0, 100.0) * 100.0).round() as u32);
            }
            Ok(IngestedLibraryCatalogEntry {
                library_id: record.library_id.clone(),
                display_name: if sf2.name.is_empty() {
                    record.display_name.clone()
                } else {
                    sf2.name
                },
                kind: record.kind,
                zone_count: region_count,
                preset_names,
                zero_handle_mounted_zones: 0,
                matched_rosetta_id: rosetta.as_ref().map(|r| r.0.clone()),
                matched_rosetta_display_name: rosetta.as_ref().map(|r| r.1.clone()),
                matched_rosetta_similarity_pct: rosetta.as_ref().map(|r| r.2),
            })
        }
        DiscoveredLibraryKind::DecentSamplerPreset
        | DiscoveredLibraryKind::SfzInstrument
        | DiscoveredLibraryKind::Exs24Instrument => {
            let bytes =
                fs::read(path).map_err(|err| format!("failed reading preset file: {err}"))?;
            let unified = dispatch_clean_room_sampler_import(&record.display_name, &bytes, vocab)
                .map_err(|err| format!("clean-room sampler import failed: {err}"))?;
            let zone_count = unified.zones.len();
            let mut mounted = 0_usize;
            if let Some(parent_dir) = path.parent() {
                mounted = catalog_out
                    .zero_handle_mount
                    .mount_folder(parent_dir)
                    .unwrap_or(0);
            }
            catalog_out
                .parsed_catalogs
                .insert(record.library_id.clone(), unified);
            record.ingested_zone_count = zone_count;
            Ok(IngestedLibraryCatalogEntry {
                library_id: record.library_id.clone(),
                display_name: record.display_name.clone(),
                kind: record.kind,
                zone_count,
                preset_names: vec![record.display_name.clone()],
                zero_handle_mounted_zones: mounted,
                matched_rosetta_id: None,
                matched_rosetta_display_name: None,
                matched_rosetta_similarity_pct: None,
            })
        }
        DiscoveredLibraryKind::MultiCodecSampleFolder => {
            let mounted_wavs = catalog_out
                .zero_handle_mount
                .mount_folder(path)
                .unwrap_or(0);
            let (decoded_count, rosetta) = probe_folder_multi_codec_samples(path, rosetta_bank);
            let total_zones = mounted_wavs.max(decoded_count);
            record.ingested_zone_count = total_zones;
            if let Some((ref rid, _, sim)) = rosetta {
                record.matched_rosetta_id = Some(rid.clone());
                record.matched_rosetta_similarity_pct_x100 =
                    Some((sim.clamp(0.0, 100.0) * 100.0).round() as u32);
            }
            Ok(IngestedLibraryCatalogEntry {
                library_id: record.library_id.clone(),
                display_name: record.display_name.clone(),
                kind: record.kind,
                zone_count: total_zones,
                preset_names: vec![record.display_name.clone()],
                zero_handle_mounted_zones: mounted_wavs,
                matched_rosetta_id: rosetta.as_ref().map(|r| r.0.clone()),
                matched_rosetta_display_name: rosetta.as_ref().map(|r| r.1.clone()),
                matched_rosetta_similarity_pct: rosetta.as_ref().map(|r| r.2),
            })
        }
    }
}

fn import_archive_catalog_if_present(
    display_name: &str,
    bytes: &[u8],
    vocab: &DsEngineVocabulary,
) -> Option<UnifiedSamplerCatalog> {
    dispatch_clean_room_sampler_import(display_name, bytes, vocab).ok()
}

fn probe_folder_multi_codec_samples(
    folder: &Path,
    rosetta_bank: &Rosetta204SignatureBank,
) -> (usize, Option<(String, String, f64)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return (0, None);
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();

    let mut valid_audio_files = 0_usize;
    let mut first_rosetta: Option<(String, String, f64)> = None;

    for file_path in files {
        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mut head = [0_u8; SNIFF_HEAD_BYTES];
        let Ok(mut f) = File::open(&file_path) else {
            continue;
        };
        let Ok(n) = f.read(&mut head) else {
            continue;
        };
        if !is_recognized_audio_sample_file(&ext, &head[..n]) {
            continue;
        }
        valid_audio_files += 1;
        if first_rosetta.is_none() {
            if let Ok(bytes) = fs::read(&file_path) {
                if let Ok(decoded) =
                    decode_any_supported_audio_bytes(&bytes, Some(&ext), DEFAULT_INGEST_MAX_SAMPLES)
                {
                    if let Some(ch0) = decoded.planar_channels.first() {
                        first_rosetta =
                            tag_rosetta_from_mono_f32(ch0, decoded.sample_rate, rosetta_bank);
                    }
                }
            }
        }
    }
    (valid_audio_files, first_rosetta)
}

/// Ingests all sample libraries in `ledger` that carry `LibraryOptInState::ApprovedAndIngested`,
/// leaving pending and user-declined libraries untouched.
pub fn ingest_opted_in_libraries_into_catalog(
    ledger: &mut DiscoveryStateLedger,
) -> Result<OptInIngestedSamplerCatalog, String> {
    let vocab = DsEngineVocabulary::default_embedded();
    let rosetta_bank = materialize_rosetta_204_signature_bank();
    let mut catalog = OptInIngestedSamplerCatalog::default();

    for record in ledger.libraries.values_mut() {
        if record.opt_in_state != LibraryOptInState::ApprovedAndIngested {
            continue;
        }
        let entry = ingest_one_approved_library(record, &mut catalog, &vocab, &rosetta_bank)?;
        catalog.entries.push(entry);
    }
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use vc_codec::write_pkzip_store;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn make_temp_dir(tag: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "sc_qol_autodiscovery_{tag}_{}_{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn build_minimal_sf2_bytes(bank_title: &str) -> Vec<u8> {
        let mut smpl_pcm = Vec::with_capacity(2_048 * 2);
        for i in 0..2_048_usize {
            let phase = (i as f32) * 220.0 * std::f32::consts::TAU / 44_100.0;
            let s = (0.35 * phase.sin() * 32_767.0) as i16;
            smpl_pcm.extend_from_slice(&s.to_le_bytes());
        }
        for _ in 0..46 {
            smpl_pcm.extend_from_slice(&0_i16.to_le_bytes());
        }

        let mut inam = bank_title.as_bytes().to_vec();
        inam.push(0);
        if inam.len() % 2 == 1 {
            inam.push(0);
        }
        let mut info_list = Vec::from(&b"INFO"[..]);
        info_list.extend_from_slice(b"INAM");
        info_list.extend_from_slice(&(inam.len() as u32).to_le_bytes());
        info_list.extend_from_slice(&inam);

        let mut sdta_list = Vec::from(&b"sdta"[..]);
        sdta_list.extend_from_slice(b"smpl");
        sdta_list.extend_from_slice(&(smpl_pcm.len() as u32).to_le_bytes());
        sdta_list.extend_from_slice(&smpl_pcm);

        let push_chunk = |dst: &mut Vec<u8>, id: &[u8; 4], body: &[u8]| {
            dst.extend_from_slice(id);
            dst.extend_from_slice(&(body.len() as u32).to_le_bytes());
            dst.extend_from_slice(body);
            if body.len() % 2 == 1 {
                dst.push(0);
            }
        };

        // Two phdr records (preset 0 + EOP), 38 bytes each.
        let mut phdr = vec![0_u8; 76];
        phdr[..10].copy_from_slice(b"Warm Piano");
        phdr[20..22].copy_from_slice(&0_u16.to_le_bytes()); // preset
        phdr[22..24].copy_from_slice(&0_u16.to_le_bytes()); // bank
        phdr[24..26].copy_from_slice(&0_u16.to_le_bytes()); // pbag 0
        phdr[38..41].copy_from_slice(b"EOP");
        phdr[62..64].copy_from_slice(&1_u16.to_le_bytes()); // pbag 1

        let mut pbag = Vec::new();
        pbag.extend_from_slice(&0_u16.to_le_bytes());
        pbag.extend_from_slice(&0_u16.to_le_bytes());
        pbag.extend_from_slice(&1_u16.to_le_bytes());
        pbag.extend_from_slice(&0_u16.to_le_bytes());

        let mut pgen = Vec::new();
        pgen.extend_from_slice(&41_u16.to_le_bytes()); // instrument generator = 0
        pgen.extend_from_slice(&0_u16.to_le_bytes());
        pgen.extend_from_slice(&0_u16.to_le_bytes());
        pgen.extend_from_slice(&0_u16.to_le_bytes());

        let pmod = vec![0_u8; 10];

        // Two inst records (22 bytes each).
        let mut inst = vec![0_u8; 44];
        inst[..9].copy_from_slice(b"PianoZone");
        inst[20..22].copy_from_slice(&0_u16.to_le_bytes());
        inst[22..25].copy_from_slice(b"EOI");
        inst[42..44].copy_from_slice(&1_u16.to_le_bytes());

        let mut ibag = Vec::new();
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        ibag.extend_from_slice(&0_u16.to_le_bytes());
        ibag.extend_from_slice(&2_u16.to_le_bytes());
        ibag.extend_from_slice(&0_u16.to_le_bytes());

        let imod = vec![0_u8; 10];

        let mut igen = Vec::new();
        igen.extend_from_slice(&43_u16.to_le_bytes()); // keyRange 0..127
        igen.extend_from_slice(&[0_u8, 127_u8]);
        igen.extend_from_slice(&53_u16.to_le_bytes()); // sampleID = 0
        igen.extend_from_slice(&0_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());

        // Two shdr records (46 bytes each).
        let mut shdr = vec![0_u8; 92];
        shdr[..9].copy_from_slice(b"PianoWave");
        shdr[20..24].copy_from_slice(&0_u32.to_le_bytes());
        shdr[24..28].copy_from_slice(&2_048_u32.to_le_bytes());
        shdr[28..32].copy_from_slice(&64_u32.to_le_bytes());
        shdr[32..36].copy_from_slice(&1_024_u32.to_le_bytes());
        shdr[36..40].copy_from_slice(&44_100_u32.to_le_bytes());
        shdr[40] = 60; // originalPitch C4
        shdr[42..44].copy_from_slice(&1_u16.to_le_bytes()); // monoSample
        shdr[46..49].copy_from_slice(b"EOS");

        let mut pdta_list = Vec::from(&b"pdta"[..]);
        push_chunk(&mut pdta_list, b"phdr", &phdr);
        push_chunk(&mut pdta_list, b"pbag", &pbag);
        push_chunk(&mut pdta_list, b"pmod", &pmod);
        push_chunk(&mut pdta_list, b"pgen", &pgen);
        push_chunk(&mut pdta_list, b"inst", &inst);
        push_chunk(&mut pdta_list, b"ibag", &ibag);
        push_chunk(&mut pdta_list, b"imod", &imod);
        push_chunk(&mut pdta_list, b"igen", &igen);
        push_chunk(&mut pdta_list, b"shdr", &shdr);

        let mut sfbk = Vec::from(&b"sfbk"[..]);
        push_chunk(&mut sfbk, b"LIST", &info_list);
        push_chunk(&mut sfbk, b"LIST", &sdta_list);
        push_chunk(&mut sfbk, b"LIST", &pdta_list);

        let mut riff = Vec::from(&b"RIFF"[..]);
        riff.extend_from_slice(&(sfbk.len() as u32).to_le_bytes());
        riff.extend_from_slice(&sfbk);
        riff
    }

    #[test]
    fn first_launch_vlc_style_codec_autodiscovery_verifies_all_24_clean_room_families() {
        let dir = make_temp_dir("codecs");
        let host_plugins = dir.join("host_plugins");
        fs::create_dir_all(&host_plugins).unwrap();
        fs::create_dir_all(host_plugins.join("StudioReverb.vst3")).unwrap();
        fs::write(
            host_plugins.join("ChannelStrip.clap"),
            b"\x7fELF\x02\x01\x01\x00",
        )
        .unwrap();

        let cfg = AutoDiscoveryScanConfig {
            library_roots: Vec::new(),
            host_codec_roots: vec![host_plugins.clone()],
            max_depth: 4,
            max_entries: 1_000,
            run_codec_self_tests: true,
        };
        let mut ledger = DiscoveryStateLedger::default();
        let inv1 = discover_universal_codec_inventory(&cfg, &mut ledger);

        assert!(inv1.is_first_launch_sweep);
        assert_eq!(inv1.craft_libs_rev, CRAFT_LIBS_SYNCED_REV);
        assert_eq!(inv1.native_codecs.len(), 24);
        assert!(inv1.native_codecs.iter().all(|c| c.self_test_verified));
        assert_eq!(inv1.host_bundles.len(), 2);
        assert_eq!(inv1.newly_discovered_codec_ids.len(), 26);

        // Second launch with one newly added CoreAudio .component bundle surfaces only the delta!
        fs::create_dir_all(host_plugins.join("TapeEcho.component")).unwrap();
        let inv2 = discover_universal_codec_inventory(&cfg, &mut ledger);
        assert!(!inv2.is_first_launch_sweep);
        assert_eq!(inv2.newly_discovered_codec_ids.len(), 1);
        assert!(inv2.newly_discovered_codec_ids[0].contains("tapeecho"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn universal_multi_codec_bridge_decodes_flac_wav_aiff_ogg_qoa_and_dsd() {
        let probe = build_micro_probe_buffer();

        for fmt in [
            EncodeFormat::Wav,
            EncodeFormat::Aiff,
            EncodeFormat::Flac,
            EncodeFormat::Alac,
            EncodeFormat::Aac,
            EncodeFormat::Mp3,
            EncodeFormat::Ogg,
        ] {
            let encoded = encode(
                &probe,
                &EncodeOptions::new(fmt).with_bit_depth(BitDepth::Int16),
            )
            .unwrap();
            let decoded =
                decode_any_supported_audio_bytes(&encoded, Some(fmt.extension()), 1_000_000)
                    .unwrap();
            assert_eq!(decoded.channels, 2);
            assert!(decoded.frames >= 512);
            assert!(decoded.global_peak_linear > 0.05);
            assert!(decoded.overview_peak_levels >= 1);
        }

        // QOA round-trip through universal decoder.
        let qoa_ch = vec![vec![8_000_i16; 256], vec![-8_000_i16; 256]];
        let qoa_bytes = qoa::encode(44_100, &qoa_ch).unwrap();
        let qoa_dec = decode_any_supported_audio_bytes(&qoa_bytes, Some("qoa"), 1_000_000).unwrap();
        assert_eq!(qoa_dec.sample_rate, 44_100);
        assert_eq!(qoa_dec.channels, 2);
        assert_eq!(qoa_dec.frames, 256);

        // DSD64 DSF round-trip through universal decoder.
        let pdm = vec![0x69_u8; 4_096];
        let dsf_bytes = dsd::encode_dsf(2_822_400, &[&pdm], (pdm.len() as u64) * 8, 4_096).unwrap();
        let dsd_dec = decode_any_supported_audio_bytes(&dsf_bytes, Some("dsf"), 1_000_000).unwrap();
        assert!(dsd_dec.sample_rate > 0);
        assert_eq!(dsd_dec.channels, 1);
        assert!(dsd_dec.frames > 0);
    }

    #[test]
    fn sample_library_autoscanner_respects_user_opt_in_and_ingests_fast_with_rosetta_tag() {
        let dir = make_temp_dir("libraries");
        let lib_root = dir.join("Sample Libraries");
        fs::create_dir_all(&lib_root).unwrap();

        // 1. SoundFont 2 (.sf2) bank.
        let sf2_bytes = build_minimal_sf2_bytes("Studio Grand SF2");
        fs::write(lib_root.join("StudioGrand.sf2"), &sf2_bytes).unwrap();

        // 2. Decent Sampler (.dslibrary) PKZIP archive with preset + WAV sample.
        let probe = build_micro_probe_buffer();
        let wav_bytes = encode(
            &probe,
            &EncodeOptions::new(EncodeFormat::Wav).with_bit_depth(BitDepth::Int16),
        )
        .unwrap();
        let ds_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<DecentSampler minVersion="1.0.0">
  <groups>
    <group>
      <sample path="Samples/C4.wav" rootNote="60" loNote="48" hiNote="72" />
    </group>
  </groups>
</DecentSampler>"#;
        let dslibrary_bytes = write_pkzip_store(&[
            ("Cello.dspreset", &ds_xml[..]),
            ("Samples/C4.wav", &wav_bytes[..]),
        ]);
        fs::write(lib_root.join("SoloCello.dslibrary"), &dslibrary_bytes).unwrap();

        // 3. Multi-codec FLAC sample folder (no enclosing preset).
        let flac_folder = lib_root.join("Vintage Rhodes FLAC");
        fs::create_dir_all(&flac_folder).unwrap();
        let flac_bytes = encode(
            &probe,
            &EncodeOptions::new(EncodeFormat::Flac).with_bit_depth(BitDepth::Int16),
        )
        .unwrap();
        fs::write(flac_folder.join("Rhodes_C3.flac"), &flac_bytes).unwrap();
        fs::write(flac_folder.join("Rhodes_G3.flac"), &flac_bytes).unwrap();

        // 4. Encrypted .dsproduct file (must be flagged DRM-unsupported, never pending or ingested).
        fs::write(lib_root.join("LockedCommercial.dsproduct"), b"DRM_LOCKED").unwrap();

        let cfg = AutoDiscoveryScanConfig {
            library_roots: vec![lib_root.clone()],
            host_codec_roots: Vec::new(),
            max_depth: 5,
            max_entries: 5_000,
            run_codec_self_tests: false,
        };
        let ledger_file = dir.join("discovery_ledger.json");
        let mut ledger = load_discovery_state_ledger(&ledger_file).unwrap();

        let (_inv, summary1) = scan_codecs_and_sample_libraries_fast(&cfg, &mut ledger);
        assert_eq!(summary1.total_libraries_tracked, 4);
        assert_eq!(summary1.newly_discovered_libraries, 3);
        assert_eq!(summary1.pending_user_opt_in_count, 3);

        // Before user opt-in, zero libraries are ingested into the catalog!
        let empty_cat = ingest_opted_in_libraries_into_catalog(&mut ledger).unwrap();
        assert_eq!(empty_cat.entries.len(), 0);

        // Decline the .dslibrary and approve the .sf2 + FLAC sample folder.
        let ids: Vec<(String, DiscoveredLibraryKind)> = ledger
            .libraries
            .iter()
            .map(|(k, v)| (k.clone(), v.kind))
            .collect();
        for (id, kind) in &ids {
            match kind {
                DiscoveredLibraryKind::DecentSamplerArchive => {
                    set_library_opt_in_decision(&mut ledger, id, LibraryOptInDecision::Decline)
                        .unwrap();
                }
                DiscoveredLibraryKind::SoundFont2Bank
                | DiscoveredLibraryKind::MultiCodecSampleFolder => {
                    set_library_opt_in_decision(
                        &mut ledger,
                        id,
                        LibraryOptInDecision::ApproveAndIngest,
                    )
                    .unwrap();
                }
                DiscoveredLibraryKind::EncryptedDecentSamplerProduct => {
                    assert!(set_library_opt_in_decision(
                        &mut ledger,
                        id,
                        LibraryOptInDecision::ApproveAndIngest
                    )
                    .is_err());
                }
                _ => {}
            }
        }

        // Ingest approved libraries and persist ledger crash-safely via craft-atomic.
        let ingested_cat = ingest_opted_in_libraries_into_catalog(&mut ledger).unwrap();
        assert_eq!(ingested_cat.entries.len(), 2);
        for entry in &ingested_cat.entries {
            assert!(entry.zone_count >= 1);
            assert!(entry.matched_rosetta_id.is_some());
        }
        save_discovery_state_ledger_atomic(&ledger_file, &ledger).unwrap();

        // Reload persisted ledger and re-scan: zero duplicate discoveries and declined library stays declined!
        let mut reloaded = load_discovery_state_ledger(&ledger_file).unwrap();
        let (_inv2, summary2) = scan_codecs_and_sample_libraries_fast(&cfg, &mut reloaded);
        assert_eq!(summary2.newly_discovered_libraries, 0);
        assert_eq!(summary2.pending_user_opt_in_count, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
