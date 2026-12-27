// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Canonical disk-backed multi-revision ledger, lineage validator, LRU pin manager,
//! and all-or-nothing session restore contract shared across VectraCraft surfaces.
//!
//! Strictly UI-free (no GPUI, Tauri, or browser dependencies) so core, CLI, mobile IPC,
//! and plugin builds share one revision/lineage implementation (`Step 0 Unification`).

use crate::{report_export, technical_report};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const SESSION_MANIFEST_FILENAME: &str = "session-manifest.json";
pub const SESSION_MANIFEST_SCHEMA_VERSION: u32 = 2;
pub const DEFAULT_MAX_RUNS_PER_SESSION: usize = 48;
pub const MAX_EVICTED_TOMBSTONES: usize = 128;
pub const DEFAULT_MAX_SESSION_DISK_BYTES: u64 = 512 * 1024 * 1024;
pub const BASELINE_RUN_KEY: &str = "baseline";
const MAX_LEDGER_JSON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_LEDGER_WAV_BYTES: u64 = 256 * 1024 * 1024;

fn read_bounded_bytes(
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

fn sha256_file_bounded(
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
struct PersistedDryRevision {
    dry_wav: String,
    cues_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent_run_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stage1_base_run_id: Option<String>,
    #[serde(default)]
    is_stage2_edit: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedPipelineRevision {
    wav_path: String,
    parent_cues_run_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedSessionManifest {
    schema_version: u32,
    id: String,
    label: String,
    is_reference: bool,
    source_wav: String,
    verify_dir: String,
    dry_wav: String,
    cues_json: String,
    active_dry_run_id: Option<String>,
    #[serde(default = "default_head_generation")]
    head_generation: u64,
    #[serde(default)]
    pinned_cues_runs: Vec<String>,
    #[serde(default)]
    cues_order: Vec<String>,
    #[serde(default)]
    cues_runs: HashMap<String, PersistedDryRevision>,
    #[serde(default)]
    evicted_cues_runs: Vec<String>,
    #[serde(default)]
    pipeline_order: Vec<String>,
    #[serde(default)]
    pipeline_runs: HashMap<String, PersistedPipelineRevision>,
    #[serde(default)]
    evicted_pipeline_runs: Vec<String>,
}

fn default_head_generation() -> u64 {
    1
}

/// Normalize `path` for directory-confinement checks:
/// - If `path` exists (or is a symlink), `std::fs::canonicalize` resolves OS symlinked temp roots
///   (e.g. `/var/folders` -> `/private/var/folders`) AND exposes any symlink escaping `base`.
///   Broken symlinks fail canonicalization and return `None`.
/// - If `path` does not yet exist on disk, canonicalizes its deepest existing ancestor and appends
///   verified `Component::Normal` segments only (rejecting `..` traversal).
fn normalize_confined_path(path: &Path) -> Option<PathBuf> {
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

fn push_bounded_tombstone(queue: &mut VecDeque<String>, run_id: String) {
    queue.retain(|x| x != &run_id);
    queue.push_back(run_id);
    while queue.len() > MAX_EVICTED_TOMBSTONES {
        queue.pop_front();
    }
}

/// Phase-1 snapshot of a planned session restore before off-lock disk validation (`A07`).
#[derive(Clone, Debug)]
pub struct PreparedSessionRestore {
    pub requested_activate: bool,
    pub observed_head_generation: u64,
    pub effective_dry_id: Option<String>,
    pub dry_wav: PathBuf,
    pub cues_json: PathBuf,
    pub verify_dir: PathBuf,
    pub stage1_base: Option<(Option<String>, PathBuf, PathBuf)>,
}

/// Phase-2 disk-validated restore payload ready for atomic in-memory + manifest commit (`A07`).
#[derive(Clone, Debug)]
pub struct ValidatedSessionRestore {
    pub prepared: PreparedSessionRestore,
    pub verification_json: Option<serde_json::Value>,
    pub cues_json_value: serde_json::Value,
    pub stage1_base_digests: Option<(Option<String>, PathBuf, PathBuf, String, String)>,
}

impl PreparedSessionRestore {
    /// Validate all referenced WAV, cue-sheet, and verification JSON artifacts on disk
    /// without holding any session lock (`A07`).
    pub fn validate_on_disk(
        self,
        require_verification_json: bool,
    ) -> Result<ValidatedSessionRestore, RevisionLedgerError> {
        let verification_json = if require_verification_json {
            let vpath = self.verify_dir.join("verification.json");
            let raw = read_bounded_bytes(
                &vpath,
                MAX_LEDGER_JSON_BYTES,
                "verification.json for restore",
            )?;
            let parsed: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| {
                RevisionLedgerError::corrupt(format!(
                    "Corrupted verification.json for restore: {e}"
                ))
            })?;
            Some(parsed)
        } else {
            None
        };

        crate::qa::read_audio(&self.dry_wav).map_err(|e| {
            RevisionLedgerError::corrupt(format!(
                "Target dry WAV failed validation during restore: {e}"
            ))
        })?;

        let cues_bytes = read_bounded_bytes(
            &self.cues_json,
            MAX_LEDGER_JSON_BYTES,
            "cues.json during restore",
        )?;
        let perf: crate::reperform::Performance =
            serde_json::from_slice(&cues_bytes).map_err(|e| {
                RevisionLedgerError::corrupt(format!(
                    "Corrupted cues.json Performance schema during restore: {e}"
                ))
            })?;
        perf.validate_source_free_packet().map_err(|e| {
            RevisionLedgerError::corrupt(format!(
                "Target cues.json failed source-free validation during restore: {e}"
            ))
        })?;
        let cues_json_value = serde_json::to_value(&perf).map_err(|e| {
            RevisionLedgerError::corrupt(format!("Failed to serialize validated cues JSON: {e}"))
        })?;

        let stage1_base_digests =
            if let Some((ref base_id, ref base_dry, ref base_cues)) = self.stage1_base {
                crate::qa::read_audio(base_dry).map_err(|e| {
                    RevisionLedgerError::corrupt(format!(
                        "Stage 1 base dry WAV failed validation during restore: {e}"
                    ))
                })?;
                let base_dry_sha = sha256_file_bounded(
                    base_dry,
                    MAX_LEDGER_WAV_BYTES,
                    "Stage 1 base dry WAV during restore",
                )?;
                let base_cues_bytes = read_bounded_bytes(
                    base_cues,
                    MAX_LEDGER_JSON_BYTES,
                    "Stage 1 base cues.json during restore",
                )?;
                let base_perf: crate::reperform::Performance =
                    serde_json::from_slice(&base_cues_bytes).map_err(|e| {
                        RevisionLedgerError::corrupt(format!(
                            "Corrupted Stage 1 base cues.json during restore: {e}"
                        ))
                    })?;
                base_perf.validate_source_free_packet().map_err(|e| {
                    RevisionLedgerError::corrupt(format!(
                        "Stage 1 base cues.json failed source-free validation: {e}"
                    ))
                })?;
                Some((
                    base_id.clone(),
                    base_dry.clone(),
                    base_cues.clone(),
                    base_dry_sha,
                    crate::digest::sha256(&base_cues_bytes),
                ))
            } else {
                None
            };

        Ok(ValidatedSessionRestore {
            prepared: self,
            verification_json,
            cues_json_value,
            stage1_base_digests,
        })
    }
}

/// Validated result of an all-or-nothing session restore.
#[derive(Clone, Debug)]
pub struct ResolvedSessionRestore {
    pub active_dry_run_id: Option<String>,
    pub dry_wav: PathBuf,
    pub cues_json: PathBuf,
    pub head_generation: u64,
    pub stage1_base: Option<(Option<String>, PathBuf, PathBuf)>,
}

/// Snapshot of in-memory ledger state used to roll back failed manifest commits (`A05`/`A07`).
#[derive(Clone)]
pub struct LedgerRollbackPoint {
    cues_runs: HashMap<String, DryRevisionEntry>,
    cues_order: VecDeque<String>,
    evicted_cues_runs: VecDeque<String>,
    active_dry_run_id: Option<String>,
    head_generation: u64,
    pinned_cues_runs: HashSet<String>,
    pipeline_runs: HashMap<String, PathBuf>,
    pipeline_run_parents: HashMap<String, String>,
    pipeline_order: VecDeque<String>,
    evicted_pipeline_runs: VecDeque<String>,
}

/// Canonical disk-backed revision ledger shared by multi-revision session surfaces.
/// Uses 1-based `head_generation` matching `AppSession::epoch()`.
pub struct RevisionLedger {
    pub id: String,
    pub label: String,
    pub is_reference: bool,
    pub source_wav: PathBuf,
    pub verify_dir: PathBuf,
    pub work_dir: PathBuf,
    pub dry_wav: PathBuf,
    pub cues_json: PathBuf,
    pub max_runs: usize,
    pub max_disk_bytes: u64,
    cues_runs: HashMap<String, DryRevisionEntry>,
    cues_order: VecDeque<String>,
    evicted_cues_runs: VecDeque<String>,
    active_dry_run_id: Option<String>,
    head_generation: u64,
    pinned_cues_runs: HashSet<String>,
    pipeline_runs: HashMap<String, PathBuf>,
    pipeline_run_parents: HashMap<String, String>,
    pipeline_order: VecDeque<String>,
    evicted_pipeline_runs: VecDeque<String>,
    report_runs: HashMap<String, PathBuf>,
    report_order: VecDeque<String>,
    pub report_exports: HashMap<String, (String, String, technical_report::ExportReceipt)>,
}

impl RevisionLedger {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        label: String,
        is_reference: bool,
        source_wav: PathBuf,
        verify_dir: PathBuf,
        work_dir: PathBuf,
        dry_wav: PathBuf,
        cues_json: PathBuf,
    ) -> Self {
        Self {
            id,
            label,
            is_reference,
            source_wav,
            verify_dir,
            work_dir,
            dry_wav,
            cues_json,
            max_runs: DEFAULT_MAX_RUNS_PER_SESSION,
            max_disk_bytes: DEFAULT_MAX_SESSION_DISK_BYTES,
            cues_runs: HashMap::new(),
            cues_order: VecDeque::new(),
            evicted_cues_runs: VecDeque::new(),
            active_dry_run_id: None,
            head_generation: 1,
            pinned_cues_runs: HashSet::new(),
            pipeline_runs: HashMap::new(),
            pipeline_run_parents: HashMap::new(),
            pipeline_order: VecDeque::new(),
            evicted_pipeline_runs: VecDeque::new(),
            report_runs: HashMap::new(),
            report_order: VecDeque::new(),
            report_exports: HashMap::new(),
        }
    }

    pub fn rollback_point(&self) -> LedgerRollbackPoint {
        LedgerRollbackPoint {
            cues_runs: self.cues_runs.clone(),
            cues_order: self.cues_order.clone(),
            evicted_cues_runs: self.evicted_cues_runs.clone(),
            active_dry_run_id: self.active_dry_run_id.clone(),
            head_generation: self.head_generation,
            pinned_cues_runs: self.pinned_cues_runs.clone(),
            pipeline_runs: self.pipeline_runs.clone(),
            pipeline_run_parents: self.pipeline_run_parents.clone(),
            pipeline_order: self.pipeline_order.clone(),
            evicted_pipeline_runs: self.evicted_pipeline_runs.clone(),
        }
    }

    pub fn restore_rollback_point(&mut self, point: LedgerRollbackPoint) {
        self.cues_runs = point.cues_runs;
        self.cues_order = point.cues_order;
        self.evicted_cues_runs = point.evicted_cues_runs;
        self.active_dry_run_id = point.active_dry_run_id;
        self.head_generation = point.head_generation;
        self.pinned_cues_runs = point.pinned_cues_runs;
        self.pipeline_runs = point.pipeline_runs;
        self.pipeline_run_parents = point.pipeline_run_parents;
        self.pipeline_order = point.pipeline_order;
        self.evicted_pipeline_runs = point.evicted_pipeline_runs;
    }

    pub fn normalize_run_id(raw: Option<&str>) -> Option<&str> {
        let clean = raw.unwrap_or("").trim();
        if clean.is_empty() || clean == BASELINE_RUN_KEY {
            None
        } else {
            Some(clean)
        }
    }

    pub fn normalize_parent_key(cues_run_id: Option<&str>) -> String {
        Self::normalize_run_id(cues_run_id)
            .unwrap_or(BASELINE_RUN_KEY)
            .to_string()
    }

    pub fn active_dry_run_id(&self) -> Option<&str> {
        self.active_dry_run_id.as_deref()
    }

    pub fn head_generation(&self) -> u64 {
        self.head_generation
    }

    pub fn report_run_path(&self, report_id: &str) -> Option<&PathBuf> {
        self.report_runs.get(report_id)
    }

    pub fn report_runs_len(&self) -> usize {
        self.report_runs.len()
    }

    pub fn has_report_run(&self, report_id: &str) -> bool {
        self.report_runs.contains_key(report_id)
    }

    pub fn evicted_cues_len(&self) -> usize {
        self.evicted_cues_runs.len()
    }

    pub fn evicted_pipeline_len(&self) -> usize {
        self.evicted_pipeline_runs.len()
    }

    pub fn mark_evicted_cues_for_test(&mut self, run_id: impl Into<String>) {
        push_bounded_tombstone(&mut self.evicted_cues_runs, run_id.into());
    }

    pub fn mark_evicted_pipeline_for_test(&mut self, run_id: impl Into<String>) {
        push_bounded_tombstone(&mut self.evicted_pipeline_runs, run_id.into());
    }

    pub fn pin_dry_run(&mut self, run_id: impl Into<String>) {
        let id = run_id.into();
        if self.cues_runs.contains_key(&id) {
            self.pinned_cues_runs.insert(id);
        }
    }

    pub fn check_expected_head_generation(
        &self,
        expected: Option<u64>,
    ) -> Result<(), RevisionLedgerError> {
        if let Some(exp) = expected {
            if exp != self.head_generation {
                return Err(RevisionLedgerError::superseded(format!(
                    "Dry revision head changed concurrently (expected generation {exp}, current {}).",
                    self.head_generation
                )));
            }
        }
        Ok(())
    }

    pub fn check_expected_active_dry(
        &self,
        expected_active_dry_run_id: Option<&str>,
    ) -> Result<(), RevisionLedgerError> {
        if let Some(raw_exp) = expected_active_dry_run_id {
            let clean_exp = Self::normalize_run_id(Some(raw_exp));
            if self.active_dry_run_id.as_deref() != clean_exp {
                return Err(RevisionLedgerError::superseded(
                    "Active dry revision changed before commit.",
                ));
            }
        }
        Ok(())
    }

    pub fn sync_retained_pins(&mut self, retained_run_ids: Option<Vec<String>>) {
        if let Some(retained) = retained_run_ids {
            self.pinned_cues_runs = retained
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty() && s != BASELINE_RUN_KEY && self.cues_runs.contains_key(s)
                })
                .collect();
        }
    }

    fn collect_referenced_paths(&self) -> HashSet<PathBuf> {
        let mut refs = HashSet::new();
        let mut insert_ref = |p: &Path| {
            if let Some(norm) = normalize_confined_path(p) {
                refs.insert(norm);
            }
            refs.insert(p.to_path_buf());
        };
        insert_ref(&self.source_wav);
        insert_ref(&self.dry_wav);
        insert_ref(&self.cues_json);
        for entry in self.cues_runs.values() {
            insert_ref(&entry.dry_wav);
            insert_ref(&entry.cues_json);
        }
        for p in self.pipeline_runs.values() {
            insert_ref(p);
        }
        for p in self.report_runs.values() {
            insert_ref(p);
        }
        refs
    }

    /// Delete evicted files inside `self.work_dir` ONLY when no remaining baseline, active,
    /// pinned, or retained entry still references the same path (`A17`).
    fn cleanup_unreferenced_paths(&self, candidates: &[PathBuf]) {
        let referenced = self.collect_referenced_paths();
        let norm_work = normalize_confined_path(&self.work_dir);
        let norm_verify = normalize_confined_path(&self.verify_dir);

        for cand in candidates {
            if rel_inside_dir(&self.work_dir, cand).is_none() {
                continue;
            }
            let is_still_referenced = referenced.contains(cand)
                || normalize_confined_path(cand)
                    .map(|n| referenced.contains(&n))
                    .unwrap_or(false);
            if is_still_referenced {
                continue;
            }
            let parent_opt = cand.parent().map(Path::to_path_buf);
            let _ = std::fs::remove_file(cand);
            if let Some(parent) = parent_opt {
                let norm_parent = normalize_confined_path(&parent);
                let is_protected_dir = norm_parent == norm_work || norm_parent == norm_verify;
                if !is_protected_dir && rel_inside_dir(&self.work_dir, &parent).is_some() {
                    // `remove_dir` succeeds only when the run directory is completely empty.
                    let _ = std::fs::remove_dir(&parent);
                }
            }
        }
    }

    fn tracked_run_disk_bytes(&self) -> u64 {
        let mut seen = HashSet::new();
        let add_base = |p: &Path, set: &mut HashSet<PathBuf>| {
            if let Some(n) = normalize_confined_path(p) {
                set.insert(n);
            }
        };
        let mut baseline_set = HashSet::new();
        add_base(&self.source_wav, &mut baseline_set);
        add_base(&self.dry_wav, &mut baseline_set);
        add_base(&self.cues_json, &mut baseline_set);

        let mut total = 0u64;
        let mut tally = |p: &Path| {
            let key = normalize_confined_path(p).unwrap_or_else(|| p.to_path_buf());
            if baseline_set.contains(&key) || !seen.insert(key) {
                return;
            }
            if let Ok(meta) = std::fs::metadata(p) {
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        };

        for entry in self.cues_runs.values() {
            tally(&entry.dry_wav);
            tally(&entry.cues_json);
        }
        for p in self.pipeline_runs.values() {
            tally(p);
        }
        total
    }

    fn enforce_cues_and_pipeline_budgets(&mut self) {
        let mut evicted_files = Vec::new();

        while self.cues_order.len() > self.max_runs {
            let evict_idx = self.cues_order.iter().position(|cand| {
                self.active_dry_run_id.as_deref() != Some(cand.as_str())
                    && !self.pinned_cues_runs.contains(cand)
            });
            let Some(idx) = evict_idx else {
                break;
            };
            if let Some(evicted) = self.cues_order.remove(idx) {
                if let Some(old) = self.cues_runs.remove(&evicted) {
                    evicted_files.push(old.dry_wav);
                    evicted_files.push(old.cues_json);
                }
                push_bounded_tombstone(&mut self.evicted_cues_runs, evicted);
            }
        }

        while self.pipeline_order.len() > self.max_runs {
            if let Some(evicted) = self.pipeline_order.pop_front() {
                if let Some(old_wav) = self.pipeline_runs.remove(&evicted) {
                    evicted_files.push(old_wav);
                }
                self.pipeline_run_parents.remove(&evicted);
                push_bounded_tombstone(&mut self.evicted_pipeline_runs, evicted);
            }
        }

        if !evicted_files.is_empty() {
            self.cleanup_unreferenced_paths(&evicted_files);
            evicted_files.clear();
        }

        while self.tracked_run_disk_bytes() > self.max_disk_bytes {
            if let Some(evicted_pipe) = self.pipeline_order.pop_front() {
                if let Some(old_wav) = self.pipeline_runs.remove(&evicted_pipe) {
                    evicted_files.push(old_wav);
                }
                self.pipeline_run_parents.remove(&evicted_pipe);
                push_bounded_tombstone(&mut self.evicted_pipeline_runs, evicted_pipe);
                self.cleanup_unreferenced_paths(&evicted_files);
                evicted_files.clear();
                continue;
            }
            let evict_idx = self.cues_order.iter().position(|cand| {
                self.active_dry_run_id.as_deref() != Some(cand.as_str())
                    && !self.pinned_cues_runs.contains(cand)
            });
            let Some(idx) = evict_idx else {
                break;
            };
            if let Some(evicted) = self.cues_order.remove(idx) {
                if let Some(old) = self.cues_runs.remove(&evicted) {
                    evicted_files.push(old.dry_wav);
                    evicted_files.push(old.cues_json);
                }
                push_bounded_tombstone(&mut self.evicted_cues_runs, evicted);
                self.cleanup_unreferenced_paths(&evicted_files);
                evicted_files.clear();
            } else {
                break;
            }
        }
    }

    pub fn record_cues_run(&mut self, run_id: String, dry_wav: PathBuf, cues_json: PathBuf) {
        self.record_cues_run_with_meta(run_id, dry_wav, cues_json, DryRevisionMeta::default());
    }

    pub fn record_cues_run_with_meta(
        &mut self,
        run_id: String,
        dry_wav: PathBuf,
        cues_json: PathBuf,
        meta: DryRevisionMeta,
    ) {
        self.evicted_cues_runs.retain(|x| x != &run_id);
        self.cues_runs.insert(
            run_id.clone(),
            DryRevisionEntry {
                dry_wav,
                cues_json,
                meta,
            },
        );
        self.cues_order.retain(|x| x != &run_id);
        self.cues_order.push_back(run_id.clone());
        self.active_dry_run_id = Some(run_id);
        self.head_generation = self.head_generation.saturating_add(1);
        self.enforce_cues_and_pipeline_budgets();
    }

    pub fn record_pipeline_run(
        &mut self,
        run_id: String,
        parent_cues_run_id: Option<&str>,
        wav_path: PathBuf,
    ) {
        let parent_key = Self::normalize_parent_key(parent_cues_run_id);
        self.evicted_pipeline_runs.retain(|x| x != &run_id);
        self.pipeline_runs.insert(run_id.clone(), wav_path);
        self.pipeline_run_parents.insert(run_id.clone(), parent_key);
        self.pipeline_order.retain(|x| x != &run_id);
        self.pipeline_order.push_back(run_id);
        self.enforce_cues_and_pipeline_budgets();
    }

    pub fn record_report_run(&mut self, report_id: String, report_json: PathBuf) {
        self.report_runs.insert(report_id.clone(), report_json);
        self.report_order.retain(|x| x != &report_id);
        self.report_order.push_back(report_id);
        let norm_work = normalize_confined_path(&self.work_dir);
        let norm_verify = normalize_confined_path(&self.verify_dir);
        while self.report_order.len() > self.max_runs {
            if let Some(evicted) = self.report_order.pop_front() {
                if let Some(old_json) = self.report_runs.remove(&evicted) {
                    if rel_inside_dir(&self.work_dir, &old_json).is_some() {
                        let referenced = self.collect_referenced_paths();
                        let old_norm = normalize_confined_path(&old_json);
                        let is_still_referenced = referenced.contains(&old_json)
                            || old_norm
                                .as_ref()
                                .map(|n| referenced.contains(n))
                                .unwrap_or(false);
                        if !is_still_referenced {
                            let _ = std::fs::remove_file(&old_json);
                        }
                        if let Some(dir) = old_json.parent() {
                            let norm_dir = normalize_confined_path(dir);
                            let is_protected_dir = norm_dir == norm_work || norm_dir == norm_verify;
                            let shares_active_artifact = norm_dir.as_ref().is_some_and(|nd| {
                                referenced.iter().any(|r| {
                                    r.parent()
                                        .and_then(normalize_confined_path)
                                        .is_some_and(|rp| rp == *nd)
                                        || normalize_confined_path(r)
                                            .is_some_and(|rn| rn.starts_with(nd))
                                })
                            });
                            if !is_protected_dir
                                && !shares_active_artifact
                                && rel_inside_dir(&self.work_dir, dir).is_some()
                            {
                                // Remove only when the run directory is empty to avoid wiping sibling artifacts.
                                let _ = std::fs::remove_dir(dir);
                            }
                        }
                    }
                }
                let prefix = format!("{evicted}:");
                self.report_exports.retain(|k, _| !k.starts_with(&prefix));
            }
        }
    }

    pub fn resolve_cues_run(
        &self,
        cues_run_id: Option<&str>,
    ) -> Result<(PathBuf, PathBuf), RevisionLedgerError> {
        let Some(clean) = Self::normalize_run_id(cues_run_id) else {
            return Ok((self.dry_wav.clone(), self.cues_json.clone()));
        };
        if let Some(entry) = self.cues_runs.get(clean) {
            return Ok((entry.dry_wav.clone(), entry.cues_json.clone()));
        }
        if self.evicted_cues_runs.iter().any(|x| x == clean) {
            return Err(RevisionLedgerError::expired(format!(
                "Requested dry revision '{clean}' has expired and been evicted. Re-run dry regeneration."
            )));
        }
        Err(RevisionLedgerError::not_found(format!(
            "Requested dry revision '{clean}' was not found in this session."
        )))
    }

    pub fn dry_run_meta(&self, cues_run_id: Option<&str>) -> Option<&DryRevisionMeta> {
        let clean = Self::normalize_run_id(cues_run_id)?;
        self.cues_runs.get(clean).map(|e| &e.meta)
    }

    pub fn resolve_pipeline_run(
        &self,
        pipeline_run_id: Option<&str>,
    ) -> Result<Option<PathBuf>, RevisionLedgerError> {
        let clean = pipeline_run_id.unwrap_or("").trim();
        if clean.is_empty() {
            return Ok(None);
        }
        if let Some(p) = self.pipeline_runs.get(clean) {
            return Ok(Some(p.clone()));
        }
        if self.evicted_pipeline_runs.iter().any(|x| x == clean) {
            return Err(RevisionLedgerError::expired(format!(
                "Requested pipeline revision '{clean}' has expired and been evicted. Re-render Stages 3-5."
            )));
        }
        Err(RevisionLedgerError::not_found(format!(
            "Requested pipeline revision '{clean}' was not found in this session."
        )))
    }

    /// Resolve a pipeline revision and verify its recorded parent dry revision matches `cues_run_id`.
    pub fn resolve_pipeline_run_for_dry(
        &self,
        pipeline_run_id: Option<&str>,
        cues_run_id: Option<&str>,
    ) -> Result<Option<PathBuf>, RevisionLedgerError> {
        let clean = pipeline_run_id.unwrap_or("").trim();
        if clean.is_empty() {
            return Ok(None);
        }
        let resolved = self.resolve_pipeline_run(Some(clean))?;
        let expected_parent = Self::normalize_parent_key(cues_run_id);
        let recorded_parent = self.pipeline_run_parents.get(clean).map(String::as_str);
        if recorded_parent != Some(expected_parent.as_str()) {
            return Err(RevisionLedgerError::lineage_mismatch(format!(
                "Pipeline run '{clean}' belongs to dry revision '{}', not '{expected_parent}'. Re-render Stages 3-5 before exporting or reporting.",
                recorded_parent.unwrap_or("unknown")
            )));
        }
        Ok(resolved)
    }

    /// Activate an existing dry revision (or baseline when `None`/`"baseline"`) after validating
    /// `expected_head_generation`, verifying the target files exist on disk, and persisting the
    /// updated manifest transactionally (`A05`/`A07`).
    pub fn activate_dry_revision(
        &mut self,
        cues_run_id: Option<&str>,
        expected_head_generation: Option<u64>,
        retained_pins: Option<Vec<String>>,
    ) -> Result<(PathBuf, PathBuf), RevisionLedgerError> {
        self.check_expected_head_generation(expected_head_generation)?;
        let clean = Self::normalize_run_id(cues_run_id).map(str::to_string);
        let pair = self.resolve_cues_run(clean.as_deref())?;
        if !pair.0.is_file() || !pair.1.is_file() {
            return Err(RevisionLedgerError::corrupt(
                "Target dry WAV or cues.json is missing on disk; activation aborted.",
            ));
        }

        let rollback = self.rollback_point();
        self.active_dry_run_id = clean.clone();
        self.head_generation = self.head_generation.saturating_add(1);
        self.sync_retained_pins(retained_pins);
        if let Some(id) = clean {
            self.pin_dry_run(id);
        }
        if let Err(err) = self.persist_manifest() {
            self.restore_rollback_point(rollback);
            return Err(err);
        }
        Ok(pair)
    }

    /// Phase 1 of all-or-nothing session restore (`A07`): resolve target paths and generation
    /// without mutating in-memory state or touching disk I/O.
    pub fn prepare_restore(
        &self,
        dry_run_id: Option<&str>,
        stage1_base_run_id: Option<&str>,
        activate: bool,
        expected_head_generation: Option<u64>,
    ) -> Result<PreparedSessionRestore, RevisionLedgerError> {
        if activate {
            self.check_expected_head_generation(expected_head_generation)?;
        }
        let requested_dry = Self::normalize_run_id(dry_run_id).map(str::to_string);
        let effective_dry_id = if dry_run_id.is_some_and(|s| !s.trim().is_empty()) {
            requested_dry
        } else {
            self.active_dry_run_id.clone()
        };
        let (dry_path, cues_path) = self.resolve_cues_run(effective_dry_id.as_deref())?;

        let explicit_base = stage1_base_run_id.map(str::trim).filter(|s| !s.is_empty());
        let inferred_base = self
            .dry_run_meta(effective_dry_id.as_deref())
            .and_then(|m| m.stage1_base_run_id.as_deref());
        let stage1_base = if let Some(req_base) = explicit_base {
            let norm_base = Self::normalize_run_id(Some(req_base)).map(str::to_string);
            let (bp, bc) = self.resolve_cues_run(norm_base.as_deref())?;
            Some((norm_base, bp, bc))
        } else if let Some(inf_base) = inferred_base {
            let norm_base = Self::normalize_run_id(Some(inf_base)).map(str::to_string);
            match self.resolve_cues_run(norm_base.as_deref()) {
                Ok((bp, bc)) => Some((norm_base, bp, bc)),
                Err(_) => None,
            }
        } else {
            None
        };

        Ok(PreparedSessionRestore {
            requested_activate: activate,
            observed_head_generation: self.head_generation,
            effective_dry_id,
            dry_wav: dry_path,
            cues_json: cues_path,
            verify_dir: self.verify_dir.clone(),
            stage1_base,
        })
    }

    /// Phase 3 of all-or-nothing session restore (`A07`): commit a disk-validated restore
    /// with generation re-verification and automatic rollback on manifest write failure.
    pub fn commit_restore(
        &mut self,
        validated: &ValidatedSessionRestore,
    ) -> Result<ResolvedSessionRestore, RevisionLedgerError> {
        let prep = &validated.prepared;
        if prep.requested_activate {
            self.check_expected_head_generation(Some(prep.observed_head_generation))?;
        }
        let (dry_path, cues_path) = self.resolve_cues_run(prep.effective_dry_id.as_deref())?;
        if let Some((ref base_id, _, _)) = prep.stage1_base {
            let _ = self.resolve_cues_run(base_id.as_deref())?;
        }

        if prep.requested_activate {
            let rollback = self.rollback_point();
            self.active_dry_run_id = prep.effective_dry_id.clone();
            self.head_generation = self.head_generation.saturating_add(1);
            if let Some(ref did) = prep.effective_dry_id {
                self.pin_dry_run(did.clone());
            }
            if let Some((Some(ref bid), _, _)) = prep.stage1_base {
                self.pin_dry_run(bid.clone());
            }
            if let Err(err) = self.persist_manifest() {
                self.restore_rollback_point(rollback);
                return Err(err);
            }
        }

        Ok(ResolvedSessionRestore {
            active_dry_run_id: prep.effective_dry_id.clone(),
            dry_wav: dry_path,
            cues_json: cues_path,
            head_generation: self.head_generation,
            stage1_base: prep.stage1_base.clone(),
        })
    }

    /// Synchronous convenience wrapper executing `prepare_restore -> validate_on_disk -> commit_restore`.
    pub fn plan_and_apply_restore(
        &mut self,
        dry_run_id: Option<&str>,
        stage1_base_run_id: Option<&str>,
        activate: bool,
        expected_head_generation: Option<u64>,
    ) -> Result<ResolvedSessionRestore, RevisionLedgerError> {
        let prepared = self.prepare_restore(
            dry_run_id,
            stage1_base_run_id,
            activate,
            expected_head_generation,
        )?;
        let validated = prepared.validate_on_disk(false)?;
        self.commit_restore(&validated)
    }

    /// Persist `session-manifest.json` atomically inside `self.work_dir` (`A05`).
    /// Fails closed if `work_dir` is missing, any tracked artifact escapes `work_dir`
    /// (including via symlink), or atomic disk persistence fails.
    pub fn persist_manifest(&self) -> Result<(), RevisionLedgerError> {
        let work_dir = std::fs::canonicalize(&self.work_dir).map_err(|e| {
            RevisionLedgerError::persistence(format!(
                "Failed to canonicalize session work_dir: {e}"
            ))
        })?;
        let source_rel = rel_inside_dir(&work_dir, &self.source_wav).ok_or_else(|| {
            RevisionLedgerError::persistence(
                "Session source_wav is outside work_dir or escaped via symlink.",
            )
        })?;
        let verify_rel = rel_inside_dir(&work_dir, &self.verify_dir).ok_or_else(|| {
            RevisionLedgerError::persistence(
                "Session verify_dir is outside work_dir or escaped via symlink.",
            )
        })?;
        let dry_rel = rel_inside_dir(&work_dir, &self.dry_wav).ok_or_else(|| {
            RevisionLedgerError::persistence(
                "Session baseline dry_wav is outside work_dir or escaped via symlink.",
            )
        })?;
        let cues_rel = rel_inside_dir(&work_dir, &self.cues_json).ok_or_else(|| {
            RevisionLedgerError::persistence(
                "Session baseline cues_json is outside work_dir or escaped via symlink.",
            )
        })?;

        let mut cues_runs = HashMap::new();
        for (rid, entry) in &self.cues_runs {
            let dr = rel_inside_dir(&work_dir, &entry.dry_wav).ok_or_else(|| {
                RevisionLedgerError::persistence(format!(
                    "Dry revision '{rid}' dry_wav is outside work_dir or escaped via symlink."
                ))
            })?;
            let cr = rel_inside_dir(&work_dir, &entry.cues_json).ok_or_else(|| {
                RevisionLedgerError::persistence(format!(
                    "Dry revision '{rid}' cues_json is outside work_dir or escaped via symlink."
                ))
            })?;
            cues_runs.insert(
                rid.clone(),
                PersistedDryRevision {
                    dry_wav: dr,
                    cues_json: cr,
                    parent_run_id: entry.meta.parent_run_id.clone(),
                    stage1_base_run_id: entry.meta.stage1_base_run_id.clone(),
                    is_stage2_edit: entry.meta.is_stage2_edit,
                    source_index: entry.meta.source_index,
                    label: entry.meta.label.clone(),
                },
            );
        }

        let mut pipeline_runs = HashMap::new();
        for (rid, wav_p) in &self.pipeline_runs {
            let wr = rel_inside_dir(&work_dir, wav_p).ok_or_else(|| {
                RevisionLedgerError::persistence(format!(
                    "Pipeline revision '{rid}' wav_path is outside work_dir or escaped via symlink."
                ))
            })?;
            let parent = self
                .pipeline_run_parents
                .get(rid)
                .cloned()
                .unwrap_or_else(|| BASELINE_RUN_KEY.to_string());
            pipeline_runs.insert(
                rid.clone(),
                PersistedPipelineRevision {
                    wav_path: wr,
                    parent_cues_run_id: parent,
                },
            );
        }

        let manifest = PersistedSessionManifest {
            schema_version: SESSION_MANIFEST_SCHEMA_VERSION,
            id: self.id.clone(),
            label: self.label.clone(),
            is_reference: self.is_reference,
            source_wav: source_rel,
            verify_dir: verify_rel,
            dry_wav: dry_rel,
            cues_json: cues_rel,
            active_dry_run_id: self.active_dry_run_id.clone(),
            head_generation: self.head_generation,
            pinned_cues_runs: self.pinned_cues_runs.iter().cloned().collect(),
            cues_order: self
                .cues_order
                .iter()
                .filter(|rid| cues_runs.contains_key(*rid))
                .cloned()
                .collect(),
            cues_runs,
            evicted_cues_runs: self.evicted_cues_runs.iter().cloned().collect(),
            pipeline_order: self
                .pipeline_order
                .iter()
                .filter(|rid| pipeline_runs.contains_key(*rid))
                .cloned()
                .collect(),
            pipeline_runs,
            evicted_pipeline_runs: self.evicted_pipeline_runs.iter().cloned().collect(),
        };
        let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| {
            RevisionLedgerError::persistence(format!(
                "Failed to serialize session-manifest.json: {e}"
            ))
        })?;
        report_export::atomic_write_bytes(&work_dir.join(SESSION_MANIFEST_FILENAME), &bytes)
            .map_err(|e| {
                RevisionLedgerError::persistence(format!(
                    "Atomic write of session-manifest.json failed: {e}"
                ))
            })
    }

    pub fn load_from_manifest(work_dir: &Path) -> Option<Self> {
        let canon_work = std::fs::canonicalize(work_dir).ok()?;
        let manifest_path = canon_work.join(SESSION_MANIFEST_FILENAME);
        let raw = read_bounded_bytes(
            &manifest_path,
            MAX_LEDGER_JSON_BYTES,
            "session-manifest.json",
        )
        .ok()?;
        let parsed: PersistedSessionManifest = serde_json::from_slice(&raw).ok()?;
        if parsed.schema_version == 0 || parsed.schema_version > SESSION_MANIFEST_SCHEMA_VERSION {
            return None;
        }
        let source_wav = resolve_inside_dir(&canon_work, &parsed.source_wav)?;
        let verify_dir = resolve_inside_dir(&canon_work, &parsed.verify_dir)?;
        let dry_wav = resolve_inside_dir(&canon_work, &parsed.dry_wav)?;
        let cues_json = resolve_inside_dir(&canon_work, &parsed.cues_json)?;
        if !source_wav.is_file() || !dry_wav.is_file() || !cues_json.is_file() {
            return None;
        }

        let mut cues_runs = HashMap::new();
        for (rid, entry) in parsed.cues_runs {
            if let (Some(dp), Some(cp)) = (
                resolve_inside_dir(&canon_work, &entry.dry_wav),
                resolve_inside_dir(&canon_work, &entry.cues_json),
            ) {
                if dp.is_file() && cp.is_file() {
                    cues_runs.insert(
                        rid,
                        DryRevisionEntry {
                            dry_wav: dp,
                            cues_json: cp,
                            meta: DryRevisionMeta {
                                parent_run_id: entry.parent_run_id,
                                stage1_base_run_id: entry.stage1_base_run_id,
                                is_stage2_edit: entry.is_stage2_edit,
                                source_index: entry.source_index,
                                label: entry.label,
                            },
                        },
                    );
                }
            }
        }
        let mut cues_order: VecDeque<String> = parsed
            .cues_order
            .into_iter()
            .filter(|rid| cues_runs.contains_key(rid))
            .collect();
        for rid in cues_runs.keys() {
            if !cues_order.contains(rid) {
                cues_order.push_back(rid.clone());
            }
        }
        let active_dry_run_id = parsed
            .active_dry_run_id
            .filter(|rid| cues_runs.contains_key(rid));
        let pinned_cues_runs: HashSet<String> = parsed
            .pinned_cues_runs
            .into_iter()
            .filter(|rid| cues_runs.contains_key(rid))
            .collect();

        let mut pipeline_runs = HashMap::new();
        let mut pipeline_run_parents = HashMap::new();
        for (rid, entry) in parsed.pipeline_runs {
            if let Some(wp) = resolve_inside_dir(&canon_work, &entry.wav_path) {
                if wp.is_file() {
                    pipeline_runs.insert(rid.clone(), wp);
                    pipeline_run_parents.insert(rid, entry.parent_cues_run_id);
                }
            }
        }
        let mut pipeline_order: VecDeque<String> = parsed
            .pipeline_order
            .into_iter()
            .filter(|rid| pipeline_runs.contains_key(rid))
            .collect();
        let mut missing_pipeline_ids: Vec<String> = pipeline_runs
            .keys()
            .filter(|rid| !pipeline_order.contains(*rid))
            .cloned()
            .collect();
        missing_pipeline_ids.sort();
        for rid in missing_pipeline_ids {
            pipeline_order.push_back(rid);
        }

        let mut evicted_cues_runs = VecDeque::new();
        for rid in parsed.evicted_cues_runs {
            push_bounded_tombstone(&mut evicted_cues_runs, rid);
        }
        let mut evicted_pipeline_runs = VecDeque::new();
        for rid in parsed.evicted_pipeline_runs {
            push_bounded_tombstone(&mut evicted_pipeline_runs, rid);
        }

        Some(Self {
            id: parsed.id,
            label: parsed.label,
            is_reference: parsed.is_reference,
            source_wav,
            verify_dir,
            work_dir: canon_work,
            dry_wav,
            cues_json,
            max_runs: DEFAULT_MAX_RUNS_PER_SESSION,
            max_disk_bytes: DEFAULT_MAX_SESSION_DISK_BYTES,
            cues_runs,
            cues_order,
            evicted_cues_runs,
            active_dry_run_id,
            head_generation: parsed.head_generation.max(1),
            pinned_cues_runs,
            pipeline_runs,
            pipeline_run_parents,
            pipeline_order,
            evicted_pipeline_runs,
            report_runs: HashMap::new(),
            report_order: VecDeque::new(),
            report_exports: HashMap::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_minimal_valid_wav(path: &Path, sample_rate: u32, samples: &[f32]) {
        crate::pipeline::write_wav_f32_atomic_with_hash(path, sample_rate, samples)
            .expect("write minimal wav");
    }

    fn write_minimal_valid_cues(path: &Path, sample_rate: u32, frames: usize) {
        let (raw, _) = crate::qa::six_note();
        let snippet: Vec<f32> = raw
            .into_iter()
            .take(frames.max(4800))
            .map(|s| f32::from(s) / 32768.0)
            .collect();
        let perf = crate::reperform::analyze_guitar(&snippet, sample_rate)
            .expect("analyze minimal test cues");
        let bytes = serde_json::to_vec(&perf).expect("serialize test cues");
        report_export::atomic_write_bytes(path, &bytes).expect("write test cues");
    }

    fn setup_disk_ledger(tag: &str) -> (PathBuf, RevisionLedger) {
        let root = std::env::temp_dir().join(format!(
            "sc_ledger_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let work_dir = root.join("session");
        let verify_dir = work_dir.join("verify");
        std::fs::create_dir_all(&verify_dir).unwrap();

        let src_wav = work_dir.join("source.wav");
        let base_dry = verify_dir.join("dry-base.wav");
        let base_cues = verify_dir.join("cues-base.json");
        let samples = vec![0.05_f32; 4800];
        write_minimal_valid_wav(&src_wav, 48_000, &samples);
        write_minimal_valid_wav(&base_dry, 48_000, &samples);
        write_minimal_valid_cues(&base_cues, 48_000, samples.len());

        let ledger = RevisionLedger::new(
            tag.into(),
            "Test".into(),
            false,
            src_wav,
            verify_dir,
            work_dir,
            base_dry,
            base_cues,
        );
        (root, ledger)
    }

    #[test]
    fn unified_ledger_uses_1_based_head_generation_and_all_or_nothing_restore() {
        let (root, mut ledger) = setup_disk_ledger("u1");
        assert_eq!(ledger.head_generation(), 1);

        let s1_dir = ledger.work_dir.join("runs").join("s1");
        let s2_dir = ledger.work_dir.join("runs").join("s2");
        std::fs::create_dir_all(&s1_dir).unwrap();
        std::fs::create_dir_all(&s2_dir).unwrap();
        let s1_wav = s1_dir.join("s1.wav");
        let s1_json = s1_dir.join("s1.json");
        let s2_wav = s2_dir.join("s2.wav");
        let samples = vec![0.08_f32; 4800];
        write_minimal_valid_wav(&s1_wav, 48_000, &samples);
        write_minimal_valid_cues(&s1_json, 48_000, samples.len());
        write_minimal_valid_wav(&s2_wav, 48_000, &samples);

        ledger.record_cues_run_with_meta(
            "stage1-v2".into(),
            s1_wav.clone(),
            s1_json.clone(),
            DryRevisionMeta {
                stage1_base_run_id: Some("stage1-v2".into()),
                is_stage2_edit: false,
                source_index: Some(3),
                ..Default::default()
            },
        );
        assert_eq!(ledger.head_generation(), 2);
        ledger.record_cues_run_with_meta(
            "stage2-edit".into(),
            s2_wav,
            s1_json,
            DryRevisionMeta {
                parent_run_id: Some("stage1-v2".into()),
                stage1_base_run_id: Some("stage1-v2".into()),
                is_stage2_edit: true,
                source_index: Some(3),
                ..Default::default()
            },
        );
        assert_eq!(ledger.head_generation(), 3);

        // Missing explicit stage1_base_run_id fails all-or-nothing without mutating active head or generation
        let bad_base =
            ledger.plan_and_apply_restore(Some("stage1-v2"), Some("missing-base"), true, Some(3));
        assert_eq!(bad_base.unwrap_err().code, "ARTIFACT_NOT_FOUND");
        assert_eq!(ledger.active_dry_run_id(), Some("stage2-edit"));
        assert_eq!(ledger.head_generation(), 3);

        // Stale expected_head_generation fails before mutating active head
        let stale = ledger.plan_and_apply_restore(Some("stage1-v2"), None, true, Some(1));
        assert_eq!(stale.unwrap_err().code, "REVISION_SUPERSEDED");
        assert_eq!(ledger.active_dry_run_id(), Some("stage2-edit"));
        assert_eq!(ledger.head_generation(), 3);

        // Corrupted target WAV on disk fails during off-lock validation BEFORE mutating head or manifest (A07)
        let corrupt_dir = ledger.work_dir.join("runs").join("corrupt");
        std::fs::create_dir_all(&corrupt_dir).unwrap();
        let corrupt_wav = corrupt_dir.join("bad.wav");
        std::fs::write(&corrupt_wav, b"NOT_A_WAV").unwrap();
        ledger.record_cues_run("corrupt-rev".into(), corrupt_wav, ledger.cues_json.clone());
        let gen_before_corrupt = ledger.head_generation();
        ledger
            .activate_dry_revision(Some("stage2-edit"), Some(gen_before_corrupt), None)
            .expect("activate stage2-edit");
        let gen_after_activate = ledger.head_generation();
        let bad_restore = ledger.plan_and_apply_restore(
            Some("corrupt-rev"),
            None,
            true,
            Some(gen_after_activate),
        );
        assert_eq!(bad_restore.unwrap_err().code, "ARTIFACT_CORRUPT");
        assert_eq!(ledger.active_dry_run_id(), Some("stage2-edit"));
        assert_eq!(ledger.head_generation(), gen_after_activate);

        // Valid restore infers stage1_base_run_id and activates atomically
        let restored = ledger
            .plan_and_apply_restore(Some("stage2-edit"), None, true, Some(gen_after_activate))
            .expect("valid restore");
        assert_eq!(restored.active_dry_run_id.as_deref(), Some("stage2-edit"));
        assert_eq!(restored.head_generation, gen_after_activate + 1);
        let (base_id, base_wav, _) = restored.stage1_base.expect("inferred stage1 base");
        assert_eq!(base_id.as_deref(), Some("stage1-v2"));
        assert_eq!(base_wav, s1_wav);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a05_symlinked_temp_root_succeeds_while_symlink_escape_outside_workdir_is_rejected() {
        use std::os::unix::fs::symlink;

        let (root, base_ledger) = setup_disk_ledger("a05-sym");
        let real_work = base_ledger.work_dir.clone();
        let alias_root = root.join("alias-link");
        symlink(&real_work, &alias_root).expect("create symlinked work_dir alias");

        // Construct ledger through the symlinked alias path (simulates macOS /var/folders -> /private/var/folders)
        let mut aliased = RevisionLedger::new(
            "alias-session".into(),
            "Alias Session".into(),
            false,
            alias_root.join("source.wav"),
            alias_root.join("verify"),
            alias_root.clone(),
            alias_root.join("verify").join("dry-base.wav"),
            alias_root.join("verify").join("cues-base.json"),
        );
        aliased
            .persist_manifest()
            .expect("manifest persistence through symlinked root alias must succeed");
        let reloaded = RevisionLedger::load_from_manifest(&alias_root)
            .expect("manifest reload through symlinked root alias must succeed");
        assert_eq!(reloaded.id, "alias-session");

        // Symlink inside work_dir pointing outside work_dir must be rejected on persist_manifest
        let outside_secret = root.join("outside-secret.wav");
        write_minimal_valid_wav(&outside_secret, 48_000, &[0.1; 512]);
        let escape_link = real_work.join("escape.wav");
        symlink(&outside_secret, &escape_link).expect("create escaping symlink");
        aliased.record_pipeline_run("bad-pipe".into(), None, escape_link);
        let err = aliased
            .persist_manifest()
            .expect_err("symlink escaping work_dir must fail persist_manifest");
        assert_eq!(err.code, "PERSISTENCE_FAILED");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a17_eviction_deletes_only_unreferenced_files_preserves_shared_cues_and_bounds_tombstones() {
        let (root, mut ledger) = setup_disk_ledger("a17");
        ledger.max_runs = 2;
        let samples = vec![0.04_f32; 1200];

        // Create run-0 with its own dry_wav and a shared cues.json that run-1 (Stage 2 edit) also uses.
        let r0_dir = ledger.work_dir.join("runs").join("r0");
        std::fs::create_dir_all(&r0_dir).unwrap();
        let r0_wav = r0_dir.join("dry.wav");
        let shared_cues = r0_dir.join("cues.json");
        write_minimal_valid_wav(&r0_wav, 48_000, &samples);
        write_minimal_valid_cues(&shared_cues, 48_000, 4800);
        ledger.record_cues_run("r0".into(), r0_wav.clone(), shared_cues.clone());

        let r1_dir = ledger.work_dir.join("runs").join("r1");
        std::fs::create_dir_all(&r1_dir).unwrap();
        let r1_wav = r1_dir.join("edited.wav");
        write_minimal_valid_wav(&r1_wav, 48_000, &samples);
        ledger.record_cues_run("r1".into(), r1_wav.clone(), shared_cues.clone());

        let r2_dir = ledger.work_dir.join("runs").join("r2");
        std::fs::create_dir_all(&r2_dir).unwrap();
        let r2_wav = r2_dir.join("dry2.wav");
        write_minimal_valid_wav(&r2_wav, 48_000, &samples);
        ledger.record_cues_run("r2".into(), r2_wav.clone(), ledger.cues_json.clone());

        // r0 was evicted: its private r0_wav must be deleted, while shared_cues (still referenced by r1) survives!
        assert!(
            !r0_wav.exists(),
            "evicted unreferenced dry.wav must be deleted from disk"
        );
        assert!(
            shared_cues.exists(),
            "cues.json shared by retained Stage 2 revision r1 must NOT be deleted"
        );
        assert!(r1_wav.exists());
        assert!(r2_wav.exists());

        // Push > MAX_EVICTED_TOMBSTONES revisions and confirm tombstones remain bounded.
        for i in 3..(MAX_EVICTED_TOMBSTONES + 20) {
            let dir = ledger.work_dir.join("runs").join(format!("r{i}"));
            std::fs::create_dir_all(&dir).unwrap();
            let wav = dir.join("dry.wav");
            write_minimal_valid_wav(&wav, 48_000, &samples);
            ledger.record_cues_run(format!("r{i}"), wav, ledger.cues_json.clone());
        }
        assert!(ledger.evicted_cues_len() <= MAX_EVICTED_TOMBSTONES);

        let _ = std::fs::remove_dir_all(&root);
    }
}
