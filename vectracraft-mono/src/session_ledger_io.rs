// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Stateless disk-confinement, streaming SHA-256 verification, bounded file reader,
//! error types, and persisted manifest DTOs for `session_ledger`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub(super) const MAX_LEDGER_JSON_BYTES: u64 = 16 * 1024 * 1024;
pub(super) const MAX_LEDGER_WAV_BYTES: u64 = 256 * 1024 * 1024;

pub(super) fn read_bounded_bytes(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, RevisionLedgerError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| RevisionLedgerError::corrupt(format!("Missing or unreadable {label}: {e}")))?;
    if !meta.file_type().is_file() {
        return Err(RevisionLedgerError::corrupt(format!(
            "{label} must be a regular file."
        )));
    }
    if meta.len() > max_bytes {
        return Err(RevisionLedgerError::corrupt(format!(
            "{label} exceeds maximum allowed size ({max_bytes} bytes)."
        )));
    }
    let file = std::fs::File::open(path)
        .map_err(|e| RevisionLedgerError::corrupt(format!("Missing or unreadable {label}: {e}")))?;
    let mut out = Vec::with_capacity((meta.len() as usize).min(1024 * 1024));
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut out)
        .map_err(|e| RevisionLedgerError::corrupt(format!("Failed reading {label}: {e}")))?;
    if out.len() as u64 > max_bytes {
        return Err(RevisionLedgerError::corrupt(format!(
            "{label} exceeds maximum allowed size ({max_bytes} bytes)."
        )));
    }
    Ok(out)
}

struct StreamingSha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl StreamingSha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], raw: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().enumerate().take(16) {
            let base = 4 * i;
            *slot = u32::from_be_bytes([raw[base], raw[base + 1], raw[base + 2], raw[base + 3]]);
        }
        for i in 16..64 {
            let a = w[i - 15];
            let b = w[i - 2];
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for (&k_i, &w_i) in Self::K.iter().zip(w.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k_i)
                .wrapping_add(w_i);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (v, q) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *v = v.wrapping_add(q);
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.saturating_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.h, &block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::compress(&mut self.h, &block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            Self::compress(&mut self.h, &block);
            self.buf.fill(0);
        } else {
            self.buf[self.buf_len..56].fill(0);
        }
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.h, &block);
        self.h.iter().map(|v| format!("{v:08x}")).collect()
    }
}

pub(super) fn sha256_file_bounded(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<String, RevisionLedgerError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| RevisionLedgerError::corrupt(format!("Missing or unreadable {label}: {e}")))?;
    if !meta.file_type().is_file() {
        return Err(RevisionLedgerError::corrupt(format!(
            "{label} must be a regular file."
        )));
    }
    if meta.len() > max_bytes {
        return Err(RevisionLedgerError::corrupt(format!(
            "{label} exceeds maximum allowed size ({max_bytes} bytes)."
        )));
    }
    let mut file = std::fs::File::open(path)
        .map_err(|e| RevisionLedgerError::corrupt(format!("Missing or unreadable {label}: {e}")))?;
    let mut hasher = StreamingSha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| RevisionLedgerError::corrupt(format!("Failed reading {label}: {e}")))?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        if total > max_bytes {
            return Err(RevisionLedgerError::corrupt(format!(
                "{label} exceeds maximum allowed size ({max_bytes} bytes)."
            )));
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize_hex())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionLedgerError {
    pub code: &'static str,
    pub message: String,
}

impl RevisionLedgerError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("ARTIFACT_NOT_FOUND", message)
    }

    pub fn expired(message: impl Into<String>) -> Self {
        Self::new("ARTIFACT_EXPIRED", message)
    }

    pub fn lineage_mismatch(message: impl Into<String>) -> Self {
        Self::new("ARTIFACT_LINEAGE_MISMATCH", message)
    }

    pub fn superseded(message: impl Into<String>) -> Self {
        Self::new("REVISION_SUPERSEDED", message)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("INVALID_INPUT", message)
    }

    pub fn persistence(message: impl Into<String>) -> Self {
        Self::new("PERSISTENCE_FAILED", message)
    }

    pub fn corrupt(message: impl Into<String>) -> Self {
        Self::new("ARTIFACT_CORRUPT", message)
    }
}

impl std::fmt::Display for RevisionLedgerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for RevisionLedgerError {}

/// Optional lineage & producing metadata recorded alongside each Stage 1 / Stage 2 dry revision.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DryRevisionMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_run_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage1_base_run_id: Option<String>,
    #[serde(default)]
    pub is_stage2_edit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DryRevisionEntry {
    pub dry_wav: PathBuf,
    pub cues_json: PathBuf,
    pub meta: DryRevisionMeta,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct PersistedDryRevision {
    pub(super) dry_wav: String,
    pub(super) cues_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) parent_run_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) stage1_base_run_id: Option<String>,
    #[serde(default)]
    pub(super) is_stage2_edit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) source_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct PersistedPipelineRevision {
    pub(super) wav_path: String,
    pub(super) parent_cues_run_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct PersistedSessionManifest {
    pub(super) schema_version: u32,
    pub(super) id: String,
    pub(super) label: String,
    pub(super) is_reference: bool,
    pub(super) source_wav: String,
    pub(super) verify_dir: String,
    pub(super) dry_wav: String,
    pub(super) cues_json: String,
    pub(super) active_dry_run_id: Option<String>,
    #[serde(default = "default_head_generation")]
    pub(super) head_generation: u64,
    #[serde(default)]
    pub(super) pinned_cues_runs: Vec<String>,
    #[serde(default)]
    pub(super) cues_order: Vec<String>,
    #[serde(default)]
    pub(super) cues_runs: HashMap<String, PersistedDryRevision>,
    #[serde(default)]
    pub(super) evicted_cues_runs: Vec<String>,
    #[serde(default)]
    pub(super) pipeline_order: Vec<String>,
    #[serde(default)]
    pub(super) pipeline_runs: HashMap<String, PersistedPipelineRevision>,
    #[serde(default)]
    pub(super) evicted_pipeline_runs: Vec<String>,
}

fn default_head_generation() -> u64 {
    1
}

/// Normalize `path` for directory-confinement checks:
/// - If `path` exists (or is a symlink), `std::fs::canonicalize` resolves OS symlinked temp roots
///   (e.g. `/var/folders` -> `/private/var/folders`) AND exposes any symlink escaping `base`.
///   Broken symlinks fail canonicalization and return `None`.
/// - If `path` does not yet exist on disk, canonicalizes the target path's deepest existing
///   ancestor and appends verified `Component::Normal` segments only (rejecting `..` traversal).
pub(super) fn normalize_confined_path(path: &Path) -> Option<PathBuf> {
    if path.as_os_str().is_empty() {
        return None;
    }
    if std::fs::symlink_metadata(path).is_ok() {
        return std::fs::canonicalize(path).ok();
    }

    let mut tail_rev: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = path;
    loop {
        if std::fs::symlink_metadata(cursor).is_ok() {
            let mut resolved = std::fs::canonicalize(cursor).ok()?;
            for seg in tail_rev.into_iter().rev() {
                resolved.push(seg);
            }
            return Some(resolved);
        }
        let name = cursor.file_name()?;
        if name == "." || name == ".." {
            return None;
        }
        tail_rev.push(name.to_os_string());
        cursor = cursor.parent()?;
        if cursor.as_os_str().is_empty() {
            break;
        }
    }

    let mut lexical = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => lexical.push(p.as_os_str()),
            Component::RootDir => lexical.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::Normal(seg) => lexical.push(seg),
            Component::ParentDir => return None,
        }
    }
    Some(lexical)
}

pub fn rel_inside_dir(base: &Path, target: &Path) -> Option<String> {
    let norm_base = normalize_confined_path(base)?;
    let norm_target = normalize_confined_path(target)?;
    let rel = norm_target.strip_prefix(&norm_base).ok()?;
    if rel.as_os_str().is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(rel.to_string_lossy().replace('\\', "/"))
}

pub fn resolve_inside_dir(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.as_os_str().is_empty()
        || rel_path.is_absolute()
        || rel_path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let joined = base.join(rel_path);
    let canon_base = std::fs::canonicalize(base).ok()?;
    let canon_joined = std::fs::canonicalize(&joined).ok()?;
    if !canon_joined.starts_with(&canon_base) {
        return None;
    }
    Some(canon_joined)
}
