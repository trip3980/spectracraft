// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Bounded sample-library directory scanner, explicit user opt-in decision gate, and fast
//! Zero-Handle + Rosetta-204 catalog ingestor (`crates/vx-instruments/src/library_autodiscovery_spokes.rs`).

use std::time::UNIX_EPOCH;

use craft_sf2::read as read_sf2_soundfont;
use craft_zip::{has_traversal_component, sanitize_path};
use vx_codec::{
    crc32_ieee, detect_clean_room_sampler_format, dispatch_clean_room_sampler_import,
    CleanRoomSamplerFormat, DsEngineVocabulary, DsPreflightError,
};

use crate::rosetta_204_signature_bank::{
    match_top3_rosetta_204_signatures, materialize_rosetta_204_signature_bank,
    Rosetta204SignatureBank,
};

use super::*;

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
    if ext_lower == "vxpack" {
        return Some((
            DiscoveredLibraryKind::VxPackDualCodecArchive,
            String::from("PKZIP VCS1 .vxpack Archive"),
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
            "dsproduct" | "vxpack" | "dslibrary" | "dspreset" | "sfz" | "sf2" | "exs"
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
        if record.kind == DiscoveredLibraryKind::EncryptedDecentSamplerProduct {
            record.opt_in_state = LibraryOptInState::DrmProtectedUnsupported;
            continue;
        }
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
        | DiscoveredLibraryKind::VxPackDualCodecArchive => {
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
        .filter(|p| {
            fs::symlink_metadata(p)
                .map(|m| !m.file_type().is_symlink() && m.is_file())
                .unwrap_or(false)
        })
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
            let within_cap = fs::symlink_metadata(&file_path)
                .map(|m| !m.file_type().is_symlink() && m.len() <= 64 * 1024 * 1024)
                .unwrap_or(false);
            if within_cap {
                if let Ok(bytes) = fs::read(&file_path) {
                    if let Ok(decoded) = decode_any_supported_audio_bytes(
                        &bytes,
                        Some(&ext),
                        DEFAULT_INGEST_MAX_SAMPLES,
                    ) {
                        if let Some(ch0) = decoded.planar_channels.first() {
                            first_rosetta =
                                tag_rosetta_from_mono_f32(ch0, decoded.sample_rate, rosetta_bank);
                        }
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
        if record.kind == DiscoveredLibraryKind::EncryptedDecentSamplerProduct {
            record.opt_in_state = LibraryOptInState::DrmProtectedUnsupported;
            record.ingested_zone_count = 0;
            continue;
        }
        match ingest_one_approved_library(record, &mut catalog, &vocab, &rosetta_bank) {
            Ok(entry) => catalog.entries.push(entry),
            Err(_) => {
                record.ingested_zone_count = 0;
            }
        }
    }
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use vx_codec::write_pkzip_store;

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

    fn make_test_wav_bytes(sample_rate: u32, freq_hz: f32, frames: usize) -> Vec<u8> {
        let samples: Vec<f32> = (0..frames)
            .map(|idx| {
                let phase = (idx as f32) * freq_hz * std::f32::consts::TAU / (sample_rate as f32);
                0.25 * phase.sin()
            })
            .collect();
        let buf = AudioBuffer {
            sample_rate,
            channels: vec![samples],
        };
        encode(
            &buf,
            &EncodeOptions::new(EncodeFormat::Wav).with_bit_depth(BitDepth::Int16),
        )
        .unwrap()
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

        let mut phdr = vec![0_u8; 76];
        phdr[..10].copy_from_slice(b"Warm Piano");
        phdr[20..22].copy_from_slice(&0_u16.to_le_bytes());
        phdr[22..24].copy_from_slice(&0_u16.to_le_bytes());
        phdr[24..26].copy_from_slice(&0_u16.to_le_bytes());
        phdr[38..41].copy_from_slice(b"EOP");
        phdr[62..64].copy_from_slice(&1_u16.to_le_bytes());

        let mut pbag = Vec::new();
        pbag.extend_from_slice(&0_u16.to_le_bytes());
        pbag.extend_from_slice(&0_u16.to_le_bytes());
        pbag.extend_from_slice(&1_u16.to_le_bytes());
        pbag.extend_from_slice(&0_u16.to_le_bytes());

        let mut pgen = Vec::new();
        pgen.extend_from_slice(&41_u16.to_le_bytes());
        pgen.extend_from_slice(&0_u16.to_le_bytes());
        pgen.extend_from_slice(&0_u16.to_le_bytes());
        pgen.extend_from_slice(&0_u16.to_le_bytes());

        let pmod = vec![0_u8; 10];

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
        igen.extend_from_slice(&43_u16.to_le_bytes());
        igen.extend_from_slice(&[0_u8, 127_u8]);
        igen.extend_from_slice(&53_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());
        igen.extend_from_slice(&0_u16.to_le_bytes());

        let mut shdr = vec![0_u8; 92];
        shdr[..9].copy_from_slice(b"PianoWave");
        shdr[20..24].copy_from_slice(&0_u32.to_le_bytes());
        shdr[24..28].copy_from_slice(&2_048_u32.to_le_bytes());
        shdr[28..32].copy_from_slice(&64_u32.to_le_bytes());
        shdr[32..36].copy_from_slice(&1_024_u32.to_le_bytes());
        shdr[36..40].copy_from_slice(&44_100_u32.to_le_bytes());
        shdr[40] = 60;
        shdr[42..44].copy_from_slice(&1_u16.to_le_bytes());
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

        let qoa_ch = vec![vec![8_000_i16; 256], vec![-8_000_i16; 256]];
        let qoa_bytes = qoa::encode(44_100, &qoa_ch).unwrap();
        let qoa_dec = decode_any_supported_audio_bytes(&qoa_bytes, Some("qoa"), 1_000_000).unwrap();
        assert_eq!(qoa_dec.sample_rate, 44_100);
        assert_eq!(qoa_dec.channels, 2);
        assert_eq!(qoa_dec.frames, 256);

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

        let sf2_bytes = build_minimal_sf2_bytes("Studio Grand SF2");
        fs::write(lib_root.join("StudioGrand.sf2"), &sf2_bytes).unwrap();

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

        let flac_folder = lib_root.join("Vintage Rhodes FLAC");
        fs::create_dir_all(&flac_folder).unwrap();
        let flac_bytes = encode(
            &probe,
            &EncodeOptions::new(EncodeFormat::Flac).with_bit_depth(BitDepth::Int16),
        )
        .unwrap();
        fs::write(flac_folder.join("Rhodes_C3.flac"), &flac_bytes).unwrap();
        fs::write(flac_folder.join("Rhodes_G3.flac"), &flac_bytes).unwrap();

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

        let empty_cat = ingest_opted_in_libraries_into_catalog(&mut ledger).unwrap();
        assert_eq!(empty_cat.entries.len(), 0);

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

        let ingested_cat = ingest_opted_in_libraries_into_catalog(&mut ledger).unwrap();
        assert_eq!(ingested_cat.entries.len(), 2);
        for entry in &ingested_cat.entries {
            assert!(entry.zone_count >= 1);
            assert!(entry.matched_rosetta_id.is_some());
        }
        save_discovery_state_ledger_atomic(&ledger_file, &ledger).unwrap();

        let mut reloaded = load_discovery_state_ledger(&ledger_file).unwrap();
        let (_inv2, summary2) = scan_codecs_and_sample_libraries_fast(&cfg, &mut reloaded);
        assert_eq!(summary2.newly_discovered_libraries, 0);
        assert_eq!(summary2.pending_user_opt_in_count, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn universal_decoder_rejects_empty_and_zero_frame_streams_and_clamps_extreme_rates() {
        assert!(decode_any_supported_audio_bytes(&[], Some("wav"), u64::MAX).is_err());
        assert!(decode_any_supported_audio_bytes(
            b"RIFF\x00\x00\x00\x00WAVE",
            Some("wav"),
            u64::MAX
        )
        .is_err());
        assert!(finalize_decoded_asset("Test", None, 48_000, vec![vec![]], None).is_err());
        assert!(finalize_decoded_asset("Test", None, 0, vec![vec![0.1]], None).is_err());

        let finalized = finalize_decoded_asset(
            "AdversarialPCM",
            None,
            u32::MAX,
            vec![
                vec![f32::NAN, f32::INFINITY, 1.0e-42, 0.5, 0.25],
                vec![0.25, f32::NEG_INFINITY, 1.0e-42],
            ],
            None,
        )
        .expect("non-empty channels sanitize cleanly");
        assert_eq!(finalized.sample_rate, 384_000);
        assert_eq!(finalized.frames, 3);
        assert!(finalized.global_peak_linear.is_finite());
        assert!(finalized
            .planar_channels
            .iter()
            .all(|ch| ch.len() == 3 && ch.iter().all(|s| s.is_finite() && !s.is_subnormal())));

        let headroom = finalize_decoded_asset(
            "Float32Headroom",
            None,
            48_000,
            vec![vec![1.414_f32, -1.25_f32]],
            None,
        )
        .expect("headroom float samples preserved");
        assert!((headroom.planar_channels[0][0] - 1.414_f32).abs() < 1.0e-5);
        assert!((headroom.global_peak_linear - 1.414_f32).abs() < 1.0e-5);
    }

    #[test]
    fn approve_all_pending_excludes_dsproduct_and_ingest_isolates_corrupt_sibling_records() {
        let dir = make_temp_dir("isolate_batch");
        let lib_root = dir.join("Libraries");
        fs::create_dir_all(&lib_root).unwrap();

        let sf2_bytes = build_minimal_sf2_bytes("Valid Grand");
        fs::write(lib_root.join("ValidGrand.sf2"), &sf2_bytes).unwrap();
        fs::write(lib_root.join("EncryptedPack.dsproduct"), b"DRM_BLOB").unwrap();
        let broken_sf2_path = lib_root.join("CorruptBank.sf2");
        fs::write(&broken_sf2_path, b"NOT_A_VALID_RIFF_SF2").unwrap();

        let cfg = AutoDiscoveryScanConfig {
            library_roots: vec![lib_root.clone()],
            host_codec_roots: Vec::new(),
            max_depth: 3,
            max_entries: 500,
            run_codec_self_tests: false,
        };
        let mut ledger = DiscoveryStateLedger::default();
        let _ = scan_codecs_and_sample_libraries_fast(&cfg, &mut ledger);

        for rec in ledger.libraries.values_mut() {
            if rec.kind == DiscoveredLibraryKind::EncryptedDecentSamplerProduct {
                rec.opt_in_state = LibraryOptInState::PendingUserOptIn;
            }
        }

        let approved = approve_all_pending_libraries(&mut ledger);
        assert_eq!(approved, 2);
        assert!(ledger.libraries.values().all(|rec| {
            rec.kind != DiscoveredLibraryKind::EncryptedDecentSamplerProduct
                || rec.opt_in_state == LibraryOptInState::DrmProtectedUnsupported
        }));

        let catalog = ingest_opted_in_libraries_into_catalog(&mut ledger)
            .expect("corrupt sibling record must not abort valid library ingestion");
        assert_eq!(catalog.entries.len(), 1);
        assert_eq!(catalog.entries[0].display_name, "Valid Grand");

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn probe_folder_multi_codec_skips_symlinks() {
        let dir = make_temp_dir("skip_symlink");
        let ext_dir = dir.join("External");
        let folder = dir.join("FolderPack");
        fs::create_dir_all(&ext_dir).unwrap();
        fs::create_dir_all(&folder).unwrap();

        let wav = make_test_wav_bytes(48_000, 220.0, 256);
        let real_wav = folder.join("RealSample.wav");
        let ext_target = ext_dir.join("SecretExternal.wav");
        fs::write(&real_wav, &wav).unwrap();
        fs::write(&ext_target, &wav).unwrap();
        std::os::unix::fs::symlink(&ext_target, folder.join("SymlinkSample.wav")).unwrap();

        let bank = materialize_rosetta_204_signature_bank();
        let (count, _) = probe_folder_multi_codec_samples(&folder, &bank);
        assert_eq!(count, 1, "symlinked WAV must be ignored cleanly");

        let _ = fs::remove_dir_all(&dir);
    }
}
