// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Bit-exact 6-container Dual-Codec hybrid pocket splicer, moved-drive mirror relinker,
//! `.vxpack` vault lookup, and tree-wide non-destructive pocket stripper.

use std::fs;
use std::path::Path;

use craft_atomic::atomic_write;
use craft_docpath::links::derive_remap;
use vx_codec::{
    crc32_ieee, decode_any_vcs1_pocket_bytes, embed_vcs1_in_flac_reusing_padding,
    embed_vcs1_in_mp3_id3v24, embed_vcs1_in_riff_or_promote_bw64, inject_m4a_uuid_vcs1_pocket,
    probe_any_dual_codec_container, read_pkzip_store, strip_vcs1_from_any_dual_codec_container,
    write_dual_codec_aiff, write_dual_codec_bw64, DecodedVcs1Pocket,
};

use super::{
    collect_read_only_audio_candidates, compute_1mib_head_tail_fingerprint, normalize_rel_slash,
    VectorMirrorCatalogIndex, VectorMirrorCatalogRecord, DEFAULT_BATCH_MAX_DEPTH,
    DEFAULT_BATCH_MAX_FILES, VECTOR_MIRROR_INDEX_FILENAME,
};

fn embed_vcs1_in_existing_bw64(raw_source: &[u8], pocket_bytes: &[u8]) -> Option<Vec<u8>> {
    if raw_source.len() < 44 || &raw_source[0..4] != b"BW64" || &raw_source[8..12] != b"WAVE" {
        return None;
    }
    let mut out = strip_vcs1_from_any_dual_codec_container(raw_source).ok()?;
    let mut ds64_body_offset: Option<usize> = None;
    let mut ds64_data_size: Option<usize> = None;
    let mut pos = 12_usize;
    while pos.saturating_add(8) <= out.len() {
        let cid = &out[pos..pos + 4];
        let sz32 = u32::from_le_bytes([out[pos + 4], out[pos + 5], out[pos + 6], out[pos + 7]]);
        let csz = if cid == b"data" && sz32 == 0xFFFF_FFFF {
            ds64_data_size?
        } else {
            sz32 as usize
        };
        let d_end = (pos + 8).checked_add(csz)?;
        if d_end > out.len() {
            return None;
        }
        if cid == b"ds64" && csz >= 28 {
            ds64_body_offset = Some(pos + 8);
            let d64 = u64::from_le_bytes([
                out[pos + 16],
                out[pos + 17],
                out[pos + 18],
                out[pos + 19],
                out[pos + 20],
                out[pos + 21],
                out[pos + 22],
                out[pos + 23],
            ]);
            ds64_data_size = usize::try_from(d64).ok();
        }
        pos = d_end.saturating_add(csz & 1).min(out.len());
    }
    let ds_off = ds64_body_offset?;
    let p_sz = u32::try_from(pocket_bytes.len()).ok()?;
    let crc = crc32_ieee(pocket_bytes).to_le_bytes();

    out.extend_from_slice(b"vcs1");
    out.extend_from_slice(&p_sz.to_le_bytes());
    out.extend_from_slice(pocket_bytes);
    if (pocket_bytes.len() & 1) == 1 {
        out.push(0);
    }
    out.extend_from_slice(b"vcrc");
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&crc);

    let bw_sz = (out.len().saturating_sub(8)) as u64;
    out[ds_off..ds_off + 8].copy_from_slice(&bw_sz.to_le_bytes());
    Some(out)
}

fn embed_vcs1_in_existing_aiff(raw_source: &[u8], pocket_bytes: &[u8]) -> Option<Vec<u8>> {
    if raw_source.len() < 20
        || &raw_source[0..4] != b"FORM"
        || (&raw_source[8..12] != b"AIFF" && &raw_source[8..12] != b"AIFC")
    {
        return None;
    }
    let mut out = strip_vcs1_from_any_dual_codec_container(raw_source).ok()?;
    if out.len() <= 12 {
        return None;
    }
    let p_sz = u32::try_from(pocket_bytes.len()).ok()?;
    let crc = crc32_ieee(pocket_bytes).to_be_bytes();

    out.extend_from_slice(b"VCS1");
    out.extend_from_slice(&p_sz.to_be_bytes());
    out.extend_from_slice(pocket_bytes);
    if (pocket_bytes.len() & 1) == 1 {
        out.push(0);
    }
    out.extend_from_slice(b"VCRC");
    out.extend_from_slice(&4_u32.to_be_bytes());
    out.extend_from_slice(&crc);

    let form_sz = u32::try_from(out.len().saturating_sub(8)).ok()?;
    out[4..8].copy_from_slice(&form_sz.to_be_bytes());
    Some(out)
}

pub(crate) fn attach_pocket_by_extension(
    lower_ext: &str,
    raw_source: &[u8],
    decoded_left: &[f32],
    decoded_right: &[f32],
    sample_rate: u32,
    pocket_bytes: &[u8],
) -> Result<(Vec<u8>, bool), String> {
    let safe_sr = sample_rate.clamp(8_000, 384_000);
    let clean_s = |v: f32| {
        if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    match lower_ext {
        "wav" | "bw64" | "rf64" => {
            if raw_source.len() >= 12 && &raw_source[0..4] == b"BW64" {
                if let Some(preserved) = embed_vcs1_in_existing_bw64(raw_source, pocket_bytes) {
                    return Ok((preserved, false));
                }
                let mut pcm16 = Vec::with_capacity(decoded_left.len() * 2);
                for (i, &left_s) in decoded_left.iter().enumerate() {
                    let l = (clean_s(left_s) * 32767.0).round() as i16;
                    let r_raw = decoded_right.get(i).copied().unwrap_or(left_s);
                    let r = (clean_s(r_raw) * 32767.0).round() as i16;
                    pcm16.push(l);
                    pcm16.push(r);
                }
                Ok((
                    write_dual_codec_bw64(&pcm16, safe_sr, 2, pocket_bytes),
                    false,
                ))
            } else {
                embed_vcs1_in_riff_or_promote_bw64(raw_source, pocket_bytes)
                    .map(|b| (b, false))
                    .map_err(|e| format!("WAV/BW64 Dual-Codec embed error: {e:?}"))
            }
        }
        "flac" => embed_vcs1_in_flac_reusing_padding(raw_source, pocket_bytes)
            .map_err(|e| format!("FLAC Dual-Codec embed error: {e:?}")),
        "aiff" | "aif" | "aifc" => {
            if let Some(preserved) = embed_vcs1_in_existing_aiff(raw_source, pocket_bytes) {
                return Ok((preserved, false));
            }
            let mut pcm16 = Vec::with_capacity(decoded_left.len());
            for &s in decoded_left {
                pcm16.push((clean_s(s) * 32767.0).round() as i16);
            }
            Ok((write_dual_codec_aiff(&pcm16, safe_sr, pocket_bytes), false))
        }
        "m4a" | "mp4" => Ok((inject_m4a_uuid_vcs1_pocket(raw_source, pocket_bytes), false)),
        "mp3" => embed_vcs1_in_mp3_id3v24(raw_source, pocket_bytes)
            .map(|b| (b, false))
            .map_err(|e| format!("MP3 ID3v2.4 Dual-Codec embed error: {e:?}")),
        other => Err(format!(
            "Container .{other} does not support in-file hybrid chunks; use MirroredVectorFolder or ConsolidatedVxpackVault"
        )),
    }
}

/// Resolves and decodes the standalone mirrored vector file matching any untouched source audio
/// file—even if `<source_root>` was moved to a different drive or parent directory—using
/// `craft_docpath::links::derive_remap`, 1-MiB head/tail `LinkIdentity`, and 24-bit PCM `CRC-32`.
pub fn lookup_mirrored_vector_for_source_file(
    mirror_root: &Path,
    current_source_file: &Path,
) -> Result<(VectorMirrorCatalogRecord, DecodedVcs1Pocket), String> {
    let idx_path = mirror_root.join(VECTOR_MIRROR_INDEX_FILENAME);
    let raw =
        fs::read_to_string(&idx_path).map_err(|e| format!("read {}: {e}", idx_path.display()))?;
    let index: VectorMirrorCatalogIndex =
        serde_json::from_str(&raw).map_err(|e| format!("parse mirror index: {e}"))?;

    let meta = fs::metadata(current_source_file)
        .map_err(|e| format!("stat {}: {e}", current_source_file.display()))?;
    let fp = compute_1mib_head_tail_fingerprint(current_source_file, meta.len())?;

    let recorded_root = Path::new(&index.recorded_source_root);
    let curr_str = current_source_file.to_string_lossy();
    let matched_record = if let Ok(rel) = current_source_file.strip_prefix(recorded_root) {
        normalize_rel_slash(rel).and_then(|rel_s| {
            index
                .records
                .iter()
                .find(|r| r.source_rel_path == rel_s && r.head_tail_fingerprint_u64 == fp)
                .cloned()
        })
    } else {
        None
    }
    .or_else(|| {
        index
            .records
            .iter()
            .find(|r| {
                let old_full = recorded_root.join(&r.source_rel_path);
                let old_str = old_full.to_string_lossy();
                let remap_ok = derive_remap(old_str.as_ref(), curr_str.as_ref()).is_some();
                remap_ok && r.source_size_bytes == meta.len() && r.head_tail_fingerprint_u64 == fp
            })
            .cloned()
    })
    .or_else(|| {
        index
            .records
            .iter()
            .find(|r| r.source_size_bytes == meta.len() && r.head_tail_fingerprint_u64 == fp)
            .cloned()
    })
    .ok_or_else(|| {
        format!(
            "No mirrored vector record matched {}",
            current_source_file.display()
        )
    })?;

    let clean_vec_rel = normalize_rel_slash(Path::new(&matched_record.vector_rel_path))
        .filter(|rel_str| {
            !rel_str.is_empty()
                && Path::new(rel_str)
                    .components()
                    .all(|comp| matches!(comp, std::path::Component::Normal(_)))
        })
        .ok_or_else(|| {
            format!(
                "Rejected unsafe vector_rel_path in mirror index: {}",
                matched_record.vector_rel_path
            )
        })?;
    let vec_path = mirror_root.join(&clean_vec_rel);
    let vec_bytes = fs::read(&vec_path).map_err(|e| format!("read {}: {e}", vec_path.display()))?;
    let decoded = decode_any_vcs1_pocket_bytes(&vec_bytes)
        .map_err(|e| format!("decode mirrored vector {}: {e:?}", vec_path.display()))?;
    Ok((matched_record, decoded))
}

/// Extracts and decodes a standalone vector twin from a single consolidated `.vxpack` vault
/// by either `source_rel_path` or `pcm24_crc32` without unpacking the archive to disk.
pub fn lookup_vector_in_consolidated_vxpack_vault(
    vault_path: &Path,
    source_rel_path: Option<&str>,
    pcm24_crc32: Option<u32>,
) -> Result<(VectorMirrorCatalogRecord, DecodedVcs1Pocket), String> {
    let vault_bytes =
        fs::read(vault_path).map_err(|e| format!("read vault {}: {e}", vault_path.display()))?;
    let entries = read_pkzip_store(&vault_bytes)
        .map_err(|e| format!("parse .vxpack vault {}: {e:?}", vault_path.display()))?;
    let (_, idx_bytes) = entries
        .iter()
        .find(|(name, _)| name == VECTOR_MIRROR_INDEX_FILENAME)
        .ok_or_else(|| "Missing vector_mirror_index.vcsidx.json in .vxpack vault".to_owned())?;
    let index: VectorMirrorCatalogIndex =
        serde_json::from_slice(idx_bytes).map_err(|e| format!("parse vault index JSON: {e}"))?;

    let rec = index
        .records
        .into_iter()
        .find(|r| match (source_rel_path, pcm24_crc32) {
            (Some(p), Some(c)) => r.source_rel_path == p && r.pcm24_crc32 == c,
            (Some(p), None) => r.source_rel_path == p,
            (None, Some(c)) => r.pcm24_crc32 == c,
            (None, None) => false,
        })
        .ok_or_else(|| "Requested track not found in consolidated .vxpack vault".to_owned())?;

    let (_, vec_bytes) = entries
        .iter()
        .find(|(name, _)| *name == rec.vector_rel_path)
        .ok_or_else(|| format!("Vault entry {} missing from archive", rec.vector_rel_path))?;
    let pocket = decode_any_vcs1_pocket_bytes(vec_bytes)
        .map_err(|e| format!("decode vault vector {}: {e:?}", rec.vector_rel_path))?;
    Ok((rec, pocket))
}

/// Non-destructively strips embedded `VCS1` Dual-Codec pockets across a folder tree of hybrid
/// `WAV`, `BW64`, `FLAC`, `AIFF`, `M4A`, and `MP3` files via `craft_atomic::atomic_write`,
/// restoring bare audio carriers cleanly.
pub fn strip_hybrid_pockets_from_tree(target_root: &Path) -> Result<usize, String> {
    let (candidates, _) = collect_read_only_audio_candidates(
        target_root,
        None,
        DEFAULT_BATCH_MAX_DEPTH,
        DEFAULT_BATCH_MAX_FILES,
    )?;
    let mut stripped_count = 0_usize;
    for cand in &candidates {
        let raw = fs::read(&cand.abs_path)
            .map_err(|e| format!("read {}: {e}", cand.abs_path.display()))?;
        if probe_any_dual_codec_container(&raw).is_some() {
            let stripped = strip_vcs1_from_any_dual_codec_container(&raw)
                .map_err(|e| format!("strip {}: {e:?}", cand.rel_slash))?;
            atomic_write(&cand.abs_path, &stripped)
                .map_err(|e| format!("atomic_write {}: {e}", cand.abs_path.display()))?;
            stripped_count = stripped_count.saturating_add(1);
        }
    }
    Ok(stripped_count)
}
