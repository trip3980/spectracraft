//! Canonical disk-backed multi-revision ledger, lineage validator, LRU pin manager,
//! and all-or-nothing session restore contract shared across SpectraCraft surfaces.
//!
//! Strictly UI-free (no GPUI, Tauri, or browser dependencies) so core, CLI, mobile IPC,
//! and plugin builds share one revision/lineage implementation (`Step 0 Unification`).

use crate::{report_export, technical_report};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Component, Path, PathBuf};

pub const SESSION_MANIFEST_FILENAME: &str = "session-manifest.json";
pub const SESSION_MANIFEST_SCHEMA_VERSION: u32 = 2;
pub const DEFAULT_MAX_RUNS_PER_SESSION: usize = 48;
pub const BASELINE_RUN_KEY: &str = "baseline";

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

pub fn rel_inside_dir(base: &Path, target: &Path) -> Option<String> {
    let rel = target.strip_prefix(base).ok()?;
    if rel.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return None;
    }
    Some(rel.to_string_lossy().replace('\\', "/"))
}

pub fn resolve_inside_dir(base: &Path, rel: &str) -> Option<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute()
        || rel_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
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

/// Validated result of an all-or-nothing session restore.
#[derive(Clone, Debug)]
pub struct ResolvedSessionRestore {
    pub active_dry_run_id: Option<String>,
    pub dry_wav: PathBuf,
    pub cues_json: PathBuf,
    pub head_generation: u64,
    pub stage1_base: Option<(Option<String>, PathBuf, PathBuf)>,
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
    cues_runs: HashMap<String, DryRevisionEntry>,
    cues_order: VecDeque<String>,
    evicted_cues_runs: HashSet<String>,
    active_dry_run_id: Option<String>,
    head_generation: u64,
    pinned_cues_runs: HashSet<String>,
    pipeline_runs: HashMap<String, PathBuf>,
    pipeline_run_parents: HashMap<String, String>,
    pipeline_order: VecDeque<String>,
    evicted_pipeline_runs: HashSet<String>,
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
            cues_runs: HashMap::new(),
            cues_order: VecDeque::new(),
            evicted_cues_runs: HashSet::new(),
            active_dry_run_id: None,
            head_generation: 1,
            pinned_cues_runs: HashSet::new(),
            pipeline_runs: HashMap::new(),
            pipeline_run_parents: HashMap::new(),
            pipeline_order: VecDeque::new(),
            evicted_pipeline_runs: HashSet::new(),
            report_runs: HashMap::new(),
            report_order: VecDeque::new(),
            report_exports: HashMap::new(),
        }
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

    pub fn mark_evicted_cues_for_test(&mut self, run_id: impl Into<String>) {
        self.evicted_cues_runs.insert(run_id.into());
    }

    pub fn mark_evicted_pipeline_for_test(&mut self, run_id: impl Into<String>) {
        self.evicted_pipeline_runs.insert(run_id.into());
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
        while self.cues_order.len() > self.max_runs {
            let evict_idx = self.cues_order.iter().position(|cand| {
                self.active_dry_run_id.as_deref() != Some(cand.as_str())
                    && !self.pinned_cues_runs.contains(cand)
            });
            let Some(idx) = evict_idx else {
                break;
            };
            if let Some(evicted) = self.cues_order.remove(idx) {
                self.cues_runs.remove(&evicted);
                self.evicted_cues_runs.insert(evicted);
            }
        }
    }

    pub fn record_pipeline_run(
        &mut self,
        run_id: String,
        parent_cues_run_id: Option<&str>,
        wav_path: PathBuf,
    ) {
        let parent_key = Self::normalize_parent_key(parent_cues_run_id);
        self.pipeline_runs.insert(run_id.clone(), wav_path);
        self.pipeline_run_parents.insert(run_id.clone(), parent_key);
        self.pipeline_order.push_back(run_id);
        while self.pipeline_order.len() > self.max_runs {
            if let Some(evicted) = self.pipeline_order.pop_front() {
                self.pipeline_runs.remove(&evicted);
                self.pipeline_run_parents.remove(&evicted);
                self.evicted_pipeline_runs.insert(evicted);
            }
        }
    }

    pub fn record_report_run(&mut self, report_id: String, report_json: PathBuf) {
        self.report_runs.insert(report_id.clone(), report_json);
        self.report_order.push_back(report_id);
        while self.report_order.len() > self.max_runs {
            if let Some(evicted) = self.report_order.pop_front() {
                if let Some(old_json) = self.report_runs.remove(&evicted) {
                    if let Some(dir) = old_json.parent() {
                        let _ = std::fs::remove_dir_all(dir);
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
        if self.evicted_cues_runs.contains(clean) {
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
        if self.evicted_pipeline_runs.contains(clean) {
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
    /// `expected_head_generation` and resolving the target artifacts.
    pub fn activate_dry_revision(
        &mut self,
        cues_run_id: Option<&str>,
        expected_head_generation: Option<u64>,
        retained_pins: Option<Vec<String>>,
    ) -> Result<(PathBuf, PathBuf), RevisionLedgerError> {
        self.check_expected_head_generation(expected_head_generation)?;
        let clean = Self::normalize_run_id(cues_run_id).map(str::to_string);
        let pair = self.resolve_cues_run(clean.as_deref())?;
        self.active_dry_run_id = clean.clone();
        self.head_generation = self.head_generation.saturating_add(1);
        self.sync_retained_pins(retained_pins);
        if let Some(id) = clean {
            self.pin_dry_run(id);
        }
        self.persist_manifest();
        Ok(pair)
    }

    /// All-or-nothing session restore:
    /// 1. Validates `expected_head_generation` FIRST when `activate` is true.
    /// 2. Resolves BOTH target `dry_run_id` and `stage1_base_run_id` before mutating any state.
    /// 3. Commits head activation and manifest persistence only when every requested revision is valid.
    pub fn plan_and_apply_restore(
        &mut self,
        dry_run_id: Option<&str>,
        stage1_base_run_id: Option<&str>,
        activate: bool,
        expected_head_generation: Option<u64>,
    ) -> Result<ResolvedSessionRestore, RevisionLedgerError> {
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

        if activate && self.active_dry_run_id != effective_dry_id {
            self.active_dry_run_id = effective_dry_id.clone();
            self.head_generation = self.head_generation.saturating_add(1);
            if let Some(ref did) = effective_dry_id {
                self.pin_dry_run(did.clone());
            }
            if let Some((Some(ref bid), _, _)) = stage1_base {
                self.pin_dry_run(bid.clone());
            }
            self.persist_manifest();
        } else if activate {
            // Even when restoring the already-active head with `activate=true`, bump generation
            // consistently so concurrent stale workers targeting the pre-restore generation are fenced.
            self.head_generation = self.head_generation.saturating_add(1);
            self.persist_manifest();
        }

        Ok(ResolvedSessionRestore {
            active_dry_run_id: effective_dry_id,
            dry_wav: dry_path,
            cues_json: cues_path,
            head_generation: self.head_generation,
            stage1_base,
        })
    }

    pub fn persist_manifest(&self) {
        let work_dir =
            std::fs::canonicalize(&self.work_dir).unwrap_or_else(|_| self.work_dir.clone());
        let Some(source_rel) = rel_inside_dir(&work_dir, &self.source_wav) else {
            return;
        };
        let Some(verify_rel) = rel_inside_dir(&work_dir, &self.verify_dir) else {
            return;
        };
        let Some(dry_rel) = rel_inside_dir(&work_dir, &self.dry_wav) else {
            return;
        };
        let Some(cues_rel) = rel_inside_dir(&work_dir, &self.cues_json) else {
            return;
        };

        let mut cues_runs = HashMap::new();
        for (rid, entry) in &self.cues_runs {
            if let (Some(dr), Some(cr)) = (
                rel_inside_dir(&work_dir, &entry.dry_wav),
                rel_inside_dir(&work_dir, &entry.cues_json),
            ) {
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
        }

        let mut pipeline_runs = HashMap::new();
        for (rid, wav_p) in &self.pipeline_runs {
            if let Some(wr) = rel_inside_dir(&work_dir, wav_p) {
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
        if let Ok(bytes) = serde_json::to_vec_pretty(&manifest) {
            let _ = report_export::atomic_write_bytes(
                &work_dir.join(SESSION_MANIFEST_FILENAME),
                &bytes,
            );
        }
    }

    pub fn load_from_manifest(work_dir: &Path) -> Option<Self> {
        let canon_work = std::fs::canonicalize(work_dir).ok()?;
        let manifest_path = canon_work.join(SESSION_MANIFEST_FILENAME);
        let raw = std::fs::read(&manifest_path).ok()?;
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
        let pipeline_order: VecDeque<String> = parsed
            .pipeline_order
            .into_iter()
            .filter(|rid| pipeline_runs.contains_key(rid))
            .collect();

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
            cues_runs,
            cues_order,
            evicted_cues_runs: parsed.evicted_cues_runs.into_iter().collect(),
            active_dry_run_id,
            head_generation: parsed.head_generation.max(1),
            pinned_cues_runs,
            pipeline_runs,
            pipeline_run_parents,
            pipeline_order,
            evicted_pipeline_runs: parsed.evicted_pipeline_runs.into_iter().collect(),
            report_runs: HashMap::new(),
            report_order: VecDeque::new(),
            report_exports: HashMap::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_ledger(id: &str) -> RevisionLedger {
        RevisionLedger::new(
            id.into(),
            "Test".into(),
            false,
            PathBuf::from("/tmp/src.wav"),
            PathBuf::from("/tmp/v"),
            PathBuf::from("/tmp/w"),
            PathBuf::from("/tmp/dry-base.wav"),
            PathBuf::from("/tmp/cues-base.json"),
        )
    }

    #[test]
    fn unified_ledger_uses_1_based_head_generation_and_all_or_nothing_restore() {
        let mut ledger = dummy_ledger("u1");
        assert_eq!(ledger.head_generation(), 1);
        ledger.record_cues_run_with_meta(
            "stage1-v2".into(),
            PathBuf::from("/tmp/s1.wav"),
            PathBuf::from("/tmp/s1.json"),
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
            PathBuf::from("/tmp/s2.wav"),
            PathBuf::from("/tmp/s1.json"),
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

        // Valid restore infers stage1_base_run_id and activates atomically
        let restored = ledger
            .plan_and_apply_restore(Some("stage2-edit"), None, true, Some(3))
            .expect("valid restore");
        assert_eq!(restored.active_dry_run_id.as_deref(), Some("stage2-edit"));
        assert_eq!(restored.head_generation, 4);
        let (base_id, base_wav, _) = restored.stage1_base.expect("inferred stage1 base");
        assert_eq!(base_id.as_deref(), Some("stage1-v2"));
        assert_eq!(base_wav, PathBuf::from("/tmp/s1.wav"));
    }
}
