// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
#![forbid(unsafe_code)]
//! Tauri 2 mobile-only shell (Android and iOS) over the canonical `vectracraft-mono` Rust core.
//!
//! Audit H1, H5, H13, H14, H15, M10, M15:
//! - Executes the entire VectraCraft workstation workflow natively via Tauri IPC with ZERO Node/Express bridge.
//! - Keeps all audio DSP, Stage 1 physics, blind Before/After reporting, settings persistence,
//!   and DAW interchange strictly inside `vectracraft-mono`.
//! - Enforces a least-privilege capability boundary via `ScopedHandleRegistry`: the WebView only
//!   receives opaque `tauri-media://<id>` handles confined to the app-owned session workspace and
//!   cannot read arbitrary host filesystem paths.
//! - Rejects unknown/evicted run IDs explicitly without silent baseline fallback (H5).
//! - Validates `StudioRig` inputs before DSP execution (H13) and never fabricates default engine
//!   state in DAW bundles (M10).

use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(feature = "tauri-native")]
use tauri::{Manager, State};

#[cfg(not(feature = "tauri-native"))]
pub(crate) struct State<'r, T: Send + Sync + 'static> {
    inner: &'r T,
}

#[cfg(not(feature = "tauri-native"))]
impl<T: Send + Sync + 'static> std::ops::Deref for State<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.inner
    }
}

pub(crate) async fn spawn_blocking_worker<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    #[cfg(feature = "tauri-native")]
    {
        tauri::async_runtime::spawn_blocking(f)
            .await
            .map_err(|err| err.to_string())
    }
    #[cfg(not(feature = "tauri-native"))]
    {
        std::thread::spawn(f)
            .join()
            .map_err(|_| "background worker thread panicked".to_string())
    }
}
use vectracraft_mono::{
    acoustic_math,
    daw_bridge::EditorTarget,
    digest, platform, qa, reference_profiles,
    reperform::{self, Performance},
    session_ledger::{RevisionLedger, RevisionLedgerError, SESSION_MANIFEST_FILENAME},
    studio_catalog, vc_codec,
};

const MAX_IPC_TITLE_LEN: usize = 160;
const MAX_UPLOAD_WAV_BYTES: usize = 256 * 1024 * 1024;
const MAX_SCOPED_READ_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SESSIONS: usize = 8;
const MAX_RUNS_PER_SESSION: usize = 36;
const MAX_SCOPED_HANDLES: usize = 256;
const MAX_CANCELLED_JOBS: usize = 256;

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn write_private_file(path: &Path, bytes: &[u8], read_only: bool) -> std::io::Result<()> {
    std::fs::write(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if read_only { 0o400 } else { 0o600 };
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = read_only;
    Ok(())
}

fn sanitize_tauri_error(raw: impl std::fmt::Display) -> String {
    let mut msg = raw.to_string();
    let temp_str = platform::temp_dir().to_string_lossy().into_owned();
    if !temp_str.is_empty() {
        msg = msg.replace(&temp_str, "<workspace>");
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cwd_str = cwd.to_string_lossy().into_owned();
        if !cwd_str.is_empty() {
            msg = msg.replace(&cwd_str, "<app>");
        }
    }
    msg.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(320)
        .collect()
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_uid(prefix: &str) -> String {
    let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{prefix}-{ts:x}-{n}")
}

/// Structured IPC error returned to the frontend transport (Audit H1, M15).
#[derive(Clone, Debug, Serialize)]
pub struct TauriError {
    pub code: String,
    pub message: String,
}

impl TauriError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    fn invalid(msg: impl Into<String>) -> Self {
        Self::new("INVALID_ARGUMENT", msg)
    }

    fn not_found(msg: impl Into<String>) -> Self {
        Self::new("ARTIFACT_NOT_FOUND", msg)
    }

    fn cancelled(msg: impl Into<String>) -> Self {
        Self::new("JOB_CANCELLED", msg)
    }

    fn internal(msg: impl Into<String>) -> Self {
        Self::new("ENGINE_ERROR", sanitize_tauri_error(msg.into()))
    }
}

fn is_job_cancelled(token: &Option<Arc<AtomicBool>>) -> bool {
    token
        .as_ref()
        .is_some_and(|flag| flag.load(Ordering::SeqCst))
}

fn sha256_file(path: &Path) -> Result<String, TauriError> {
    let meta = std::fs::metadata(path).map_err(|e| TauriError::internal(e.to_string()))?;
    if !meta.is_file() {
        return Err(TauriError::invalid(
            "Artifact path must reference a regular file.",
        ));
    }
    if meta.len() > MAX_SCOPED_READ_BYTES {
        return Err(TauriError::invalid(
            "Artifact file exceeds maximum allowed hash read size (256 MiB).",
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| TauriError::internal(e.to_string()))?;
    Ok(digest::sha256(&bytes))
}

impl From<RevisionLedgerError> for TauriError {
    fn from(err: RevisionLedgerError) -> Self {
        Self::new(err.code, err.message)
    }
}

impl std::fmt::Display for TauriError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

/// Confined opaque media handle registry (Audit M15).
/// Maps `tauri-media://<id>` strictly to canonicalized files under `workspace_root`.
pub struct ScopedHandleRegistry {
    workspace_root: PathBuf,
    handles: HashMap<String, PathBuf>,
    order: VecDeque<String>,
}

impl ScopedHandleRegistry {
    pub fn new(workspace_root: PathBuf) -> Self {
        let _ = ensure_private_dir(&workspace_root);
        let canonical = std::fs::canonicalize(&workspace_root).unwrap_or(workspace_root);
        Self {
            workspace_root: canonical,
            handles: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    /// Register a file strictly inside `workspace_root` and return an opaque `tauri-media://<id>` handle.
    pub fn register(&mut self, file_path: &Path) -> Result<String, TauriError> {
        let canonical = std::fs::canonicalize(file_path)
            .map_err(|_| TauriError::not_found("Artifact file does not exist or is unreadable."))?;
        if !canonical.starts_with(&self.workspace_root) {
            return Err(TauriError::new(
                "PATH_OUT_OF_SCOPE",
                "Refused to register media handle outside the app-owned session workspace.",
            ));
        }
        if !canonical.is_file() {
            return Err(TauriError::invalid(
                "Media handle must reference a regular file.",
            ));
        }
        let key = format!("tauri-media://{}", next_uid("m"));
        self.handles.insert(key.clone(), canonical);
        self.order.push_back(key.clone());
        while self.order.len() > MAX_SCOPED_HANDLES {
            if let Some(old) = self.order.pop_front() {
                self.handles.remove(&old);
            }
        }
        Ok(key)
    }

    /// Resolve ONLY opaque `tauri-media://<id>` handles. Any raw host filesystem path is rejected.
    pub fn resolve(&self, handle: &str) -> Result<PathBuf, TauriError> {
        let clean = handle.trim().split('?').next().unwrap_or("").trim();
        if !clean.starts_with("tauri-media://") {
            return Err(TauriError::new(
                "FORBIDDEN_PATH",
                "Direct host filesystem paths are forbidden; use an opaque tauri-media:// handle.",
            ));
        }
        let path = self.handles.get(clean).ok_or_else(|| {
            TauriError::not_found("Requested media handle is unknown or expired.")
        })?;
        let canonical = std::fs::canonicalize(path).map_err(|_| {
            TauriError::not_found("Requested media artifact is no longer available.")
        })?;
        if !canonical.starts_with(&self.workspace_root) {
            return Err(TauriError::new(
                "PATH_OUT_OF_SCOPE",
                "Resolved media handle escaped app-owned session workspace.",
            ));
        }
        Ok(canonical)
    }
}

/// Tauri mobile sessions delegate revision tracking, parent-dry lineage checks, LRU pinning,
/// manifest persistence, and all-or-nothing restore directly to `vectracraft_mono::session_ledger::RevisionLedger`.
type TauriSessionRecord = RevisionLedger;

#[allow(clippy::too_many_arguments)]
fn new_tauri_session_record(
    id: String,
    label: String,
    is_reference: bool,
    source_wav: PathBuf,
    verify_dir: PathBuf,
    work_dir: PathBuf,
    dry_wav: PathBuf,
    cues_json: PathBuf,
) -> TauriSessionRecord {
    let mut ledger = RevisionLedger::new(
        id,
        label,
        is_reference,
        source_wav,
        verify_dir,
        work_dir,
        dry_wav,
        cues_json,
    );
    ledger.max_runs = MAX_RUNS_PER_SESSION;
    ledger
}

fn load_tauri_session_manifest(work_dir: &Path) -> Option<TauriSessionRecord> {
    let mut ledger = RevisionLedger::load_from_manifest(work_dir)?;
    ledger.max_runs = MAX_RUNS_PER_SESSION;
    Some(ledger)
}

type SessionFlattenState = (
    Vec<vc_codec::VectorCanvasLayer>,
    Option<vc_codec::CompoundFlattenReceipt>,
);

pub struct TauriAppState {
    registry: ScopedHandleRegistry,
    app_data_dir: Option<PathBuf>,
    sessions: HashMap<String, TauriSessionRecord>,
    session_order: VecDeque<String>,
    flatten_states: HashMap<String, SessionFlattenState>,
    active_job_tokens: HashMap<String, Arc<AtomicBool>>,
    cancelled_jobs: HashSet<String>,
    cancelled_order: VecDeque<String>,
}

impl TauriAppState {
    fn with_dirs(workspace_root: PathBuf, app_data_dir: Option<PathBuf>) -> Self {
        if let Some(ref data_dir) = app_data_dir {
            let _ = ensure_private_dir(data_dir);
        }
        let mut state = Self {
            registry: ScopedHandleRegistry::new(workspace_root),
            app_data_dir,
            sessions: HashMap::new(),
            session_order: VecDeque::new(),
            flatten_states: HashMap::new(),
            active_job_tokens: HashMap::new(),
            cancelled_jobs: HashSet::new(),
            cancelled_order: VecDeque::new(),
        };
        state.rehydrate_persisted_sessions();
        state
    }

    fn rehydrate_persisted_sessions(&mut self) {
        let root = self.registry.workspace_root().to_path_buf();
        let Ok(entries) = std::fs::read_dir(&root) else {
            return;
        };
        let mut loaded = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join(SESSION_MANIFEST_FILENAME).is_file() {
                if let Some(rec) = load_tauri_session_manifest(&path) {
                    loaded.push(rec);
                }
            }
        }
        loaded.sort_by(|a, b| a.id.cmp(&b.id));
        for rec in loaded {
            let id = rec.id.clone();
            self.sessions.insert(id.clone(), rec);
            self.session_order.retain(|x| x != &id);
            self.session_order.push_back(id);
        }
    }

    fn ensure_session_rehydrated(&mut self, session_id: &str) -> bool {
        if self.sessions.contains_key(session_id) {
            return true;
        }
        let clean = session_id.trim();
        if clean.is_empty()
            || clean != session_id
            || clean.contains('\0')
            || clean.contains(':')
            || clean.contains('/')
            || clean.contains('\\')
        {
            return false;
        }
        let mut comps = Path::new(clean).components();
        let is_single_normal = matches!(
            (comps.next(), comps.next()),
            (Some(std::path::Component::Normal(_)), None)
        );
        if !is_single_normal {
            return false;
        }
        let candidate = self.registry.workspace_root().join(clean);
        let Ok(canonical) = std::fs::canonicalize(&candidate) else {
            return false;
        };
        if !canonical.starts_with(self.registry.workspace_root()) || !canonical.is_dir() {
            return false;
        }
        if let Some(rec) = load_tauri_session_manifest(&canonical) {
            if rec.id == clean {
                let id = rec.id.clone();
                self.sessions.insert(id.clone(), rec);
                self.session_order.retain(|x| x != &id);
                self.session_order.push_back(id);
                return true;
            }
        }
        false
    }

    #[cfg(test)]
    fn new() -> Self {
        let root = platform::temp_dir().join(format!(
            "vectracraft-tauri-{}-{}",
            std::process::id(),
            next_uid("test")
        ));
        Self::with_dirs(root, None)
    }

    fn register_job_token(
        &mut self,
        job_id: Option<&str>,
    ) -> Result<Option<(String, Arc<AtomicBool>)>, TauriError> {
        let Some(raw) = job_id else {
            return Ok(None);
        };
        let clean = raw.trim();
        if clean.is_empty() {
            return Ok(None);
        }
        if self.cancelled_jobs.contains(clean) {
            return Err(TauriError::cancelled(
                "Job was cancelled before execution began.",
            ));
        }
        let token = Arc::new(AtomicBool::new(false));
        self.active_job_tokens
            .insert(clean.to_string(), token.clone());
        Ok(Some((clean.to_string(), token)))
    }

    fn finish_job_token(&mut self, job_id: Option<&str>) {
        if let Some(clean) = job_id.map(str::trim).filter(|s| !s.is_empty()) {
            self.active_job_tokens.remove(clean);
        }
    }

    fn record_cancelled_job(&mut self, job_id: String) {
        if let Some(token) = self.active_job_tokens.get(&job_id) {
            token.store(true, Ordering::SeqCst);
        }
        if self.cancelled_jobs.insert(job_id.clone()) {
            self.cancelled_order.push_back(job_id);
            while self.cancelled_order.len() > MAX_CANCELLED_JOBS {
                if let Some(old) = self.cancelled_order.pop_front() {
                    self.cancelled_jobs.remove(&old);
                }
            }
        }
    }

    fn insert_session(&mut self, rec: TauriSessionRecord) -> Result<(), TauriError> {
        if let Err(err) = rec.persist_manifest() {
            if !rec.is_reference {
                let _ = std::fs::remove_dir_all(&rec.work_dir);
            }
            return Err(err.into());
        }
        let id = rec.id.clone();
        self.sessions.insert(id.clone(), rec);
        self.session_order.retain(|x| x != &id);
        self.session_order.push_back(id);
        while self.session_order.len() > MAX_SESSIONS {
            if let Some(oldest) = self.session_order.pop_front() {
                self.flatten_states.remove(&oldest);
                if let Some(removed) = self.sessions.remove(&oldest) {
                    if !removed.is_reference {
                        let _ = std::fs::remove_dir_all(&removed.work_dir);
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct ManagedAppState(pub Mutex<TauriAppState>);

fn sanitize_ipc_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_IPC_TITLE_LEN)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "VectraCraft Session".to_string()
    } else {
        trimmed.to_string()
    }
}

fn sanitize_display_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("uploaded-audio.wav");
    let clean: String = base
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .take(120)
        .collect();
    let trimmed = clean.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '.') {
        "uploaded-audio.wav".to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_pattern(s: &str) -> Option<studio_catalog::Pattern> {
    match s.to_ascii_lowercase().as_str() {
        "omni" => Some(studio_catalog::Pattern::Omni),
        "wide_cardioid" | "wide" => Some(studio_catalog::Pattern::WideCardioid),
        "cardioid" => Some(studio_catalog::Pattern::Cardioid),
        "supercardioid" | "super" => Some(studio_catalog::Pattern::Supercardioid),
        "hypercardioid" | "hyper" => Some(studio_catalog::Pattern::Hypercardioid),
        "figure8" | "figure_8" | "figure-8" => Some(studio_catalog::Pattern::Figure8),
        _ => None,
    }
}

fn pattern_key(p: studio_catalog::Pattern) -> &'static str {
    match p {
        studio_catalog::Pattern::Omni => "omni",
        studio_catalog::Pattern::WideCardioid => "wide_cardioid",
        studio_catalog::Pattern::Cardioid => "cardioid",
        studio_catalog::Pattern::Supercardioid => "supercardioid",
        studio_catalog::Pattern::Hypercardioid => "hypercardioid",
        studio_catalog::Pattern::Figure8 => "figure8",
    }
}

fn room_preset_key(p: studio_catalog::RoomPreset) -> &'static str {
    match p {
        studio_catalog::RoomPreset::Small => "small",
        studio_catalog::RoomPreset::Medium => "medium",
        studio_catalog::RoomPreset::Large => "large",
        studio_catalog::RoomPreset::Open => "open",
        studio_catalog::RoomPreset::Direct => "direct",
    }
}

fn parse_room_preset(s: &str) -> studio_catalog::RoomPreset {
    match s.to_ascii_lowercase().as_str() {
        "medium" => studio_catalog::RoomPreset::Medium,
        "large" => studio_catalog::RoomPreset::Large,
        "open" | "open_field" => studio_catalog::RoomPreset::Open,
        "direct" => studio_catalog::RoomPreset::Direct,
        _ => studio_catalog::RoomPreset::Small,
    }
}

fn source_symbol_key(sym: studio_catalog::SourceSymbol) -> &'static str {
    match sym {
        studio_catalog::SourceSymbol::Unknown => "unknown",
        studio_catalog::SourceSymbol::Guitar => "guitar",
        studio_catalog::SourceSymbol::Amp => "amp",
        studio_catalog::SourceSymbol::Bowed => "bowed",
        studio_catalog::SourceSymbol::Wind => "wind",
        studio_catalog::SourceSymbol::Brass => "brass",
        studio_catalog::SourceSymbol::Percussion => "percussion",
        studio_catalog::SourceSymbol::Keyboard => "keyboard",
        studio_catalog::SourceSymbol::Voice => "voice",
        studio_catalog::SourceSymbol::Ensemble => "ensemble",
    }
}

fn parse_finite_f32(val: &serde_json::Value, field: &str) -> Result<f32, TauriError> {
    let raw = val
        .as_f64()
        .ok_or_else(|| TauriError::invalid(format!("{field} must be a finite number")))?;
    let cast = raw as f32;
    if !raw.is_finite() || !cast.is_finite() {
        return Err(TauriError::invalid(format!(
            "{field} must be a finite f32 number"
        )));
    }
    Ok(cast)
}

fn parse_usize_u64(val: &serde_json::Value, field: &str) -> Result<usize, TauriError> {
    let raw = val
        .as_u64()
        .ok_or_else(|| TauriError::invalid(format!("{field} must be a non-negative integer")))?;
    usize::try_from(raw)
        .map_err(|_| TauriError::invalid(format!("{field} exceeds platform index range")))
}

fn parse_vec3_f32(val: &serde_json::Value, field: &str) -> Result<[f32; 3], TauriError> {
    let arr = val
        .as_array()
        .ok_or_else(|| TauriError::invalid(format!("{field} must be an array of 3 numbers")))?;
    if arr.len() != 3 {
        return Err(TauriError::invalid(format!(
            "{field} must contain exactly 3 finite numbers"
        )));
    }
    Ok([
        parse_finite_f32(&arr[0], &format!("{field}[0]"))?,
        parse_finite_f32(&arr[1], &format!("{field}[1]"))?,
        parse_finite_f32(&arr[2], &format!("{field}[2]"))?,
    ])
}

pub fn parse_studio_rig_config(
    cfg: &serde_json::Value,
    sources: &[studio_catalog::SourceEntry],
    mics: &[studio_catalog::MicEntry],
    surfaces: &[studio_catalog::SurfaceEntry],
) -> Result<studio_catalog::StudioRig, TauriError> {
    if !cfg.is_object() {
        return Err(TauriError::invalid(
            "StudioRig config must be a JSON object",
        ));
    }
    let mut rig = studio_catalog::StudioRig::default();
    if let Some(p_val) = cfg.get("room_preset").filter(|v| !v.is_null()) {
        let p = p_val
            .as_str()
            .ok_or_else(|| TauriError::invalid("room_preset must be a string"))?;
        rig.apply_preset(parse_room_preset(p));
    }
    if let Some(dims_val) = cfg.get("dimensions_m").filter(|v| !v.is_null()) {
        rig.dimensions_m = parse_vec3_f32(dims_val, "dimensions_m")?;
    }
    if let Some(idx_val) = cfg.get("source_index").filter(|v| !v.is_null()) {
        rig.source_index = parse_usize_u64(idx_val, "source_index")?;
    }
    if let Some(off_val) = cfg.get("source_offset_m").filter(|v| !v.is_null()) {
        rig.source_offset_m = parse_vec3_f32(off_val, "source_offset_m")?;
    }
    if let Some(v) = cfg.get("source_lock_center_xy").filter(|v| !v.is_null()) {
        rig.source_lock_center_xy = v
            .as_bool()
            .ok_or_else(|| TauriError::invalid("source_lock_center_xy must be a boolean"))?;
    }
    if let Some(v) = cfg.get("source_lock_height_5ft").filter(|v| !v.is_null()) {
        rig.source_lock_height_5ft = v
            .as_bool()
            .ok_or_else(|| TauriError::invalid("source_lock_height_5ft must be a boolean"))?;
    }
    if let Some(faces_val) = cfg.get("surface_faces").filter(|v| !v.is_null()) {
        let faces = faces_val.as_array().ok_or_else(|| {
            TauriError::invalid("surface_faces must be an array of 6 surface indices")
        })?;
        if faces.len() != 6 {
            return Err(TauriError::invalid(
                "surface_faces must contain exactly 6 surface indices",
            ));
        }
        for (i, f) in faces.iter().enumerate() {
            rig.surface_faces[i] = parse_usize_u64(f, &format!("surface_faces[{i}]"))?;
        }
    }
    if let Some(t_val) = cfg.get("temperature_c").filter(|v| !v.is_null()) {
        rig.temperature_c = parse_finite_f32(t_val, "temperature_c")?;
    }
    if let Some(mics_val) = cfg.get("mics").filter(|v| !v.is_null()) {
        let mic_arr = mics_val
            .as_array()
            .ok_or_else(|| TauriError::invalid("StudioRig.mics must be an array"))?;
        if mic_arr.is_empty() {
            return Err(TauriError::invalid(
                "StudioRig.mics cannot be empty (at least 1 mic slot is required)",
            ));
        }
        if mic_arr.len() > studio_catalog::StudioRig::MAX_MIC_SLOTS {
            return Err(TauriError::invalid(format!(
                "StudioRig.mics exceeds maximum {} slots",
                studio_catalog::StudioRig::MAX_MIC_SLOTS
            )));
        }
        let mut parsed = Vec::with_capacity(mic_arr.len());
        for (mi, mv) in mic_arr.iter().enumerate() {
            if !mv.is_object() {
                return Err(TauriError::invalid(format!(
                    "StudioRig.mics[{mi}] must be a JSON object"
                )));
            }
            let mut slot = studio_catalog::MicSlot::sm7_baseline();
            slot.label = mv
                .get("label")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Mic {}", mi + 1));
            if let Some(ci_val) = mv.get("catalog_index").filter(|v| !v.is_null()) {
                slot.catalog_index = parse_usize_u64(ci_val, &format!("mics[{mi}].catalog_index"))?;
            }
            if let Some(ps_val) = mv.get("pattern_override").filter(|v| !v.is_null()) {
                let ps = ps_val.as_str().ok_or_else(|| {
                    TauriError::invalid(format!("mics[{mi}].pattern_override must be a string"))
                })?;
                if ps.trim().is_empty() {
                    slot.pattern_override = None;
                } else {
                    let pat = parse_pattern(ps.trim()).ok_or_else(|| {
                        TauriError::invalid(format!(
                            "mics[{mi}].pattern_override '{ps}' is not a supported polar pattern"
                        ))
                    })?;
                    slot.pattern_override = Some(pat);
                }
            }
            if let Some(off_val) = mv.get("offset_m").filter(|v| !v.is_null()) {
                slot.offset_m = parse_vec3_f32(off_val, &format!("mics[{mi}].offset_m"))?;
            }
            if let Some(aim) = mv.get("aim").filter(|v| !v.is_null()) {
                if !aim.is_object() {
                    return Err(TauriError::invalid(format!(
                        "mics[{mi}].aim must be a JSON object"
                    )));
                }
                if let Some(v) = aim.get("tilt_x_deg").filter(|v| !v.is_null()) {
                    slot.aim.tilt_x_deg =
                        parse_finite_f32(v, &format!("mics[{mi}].aim.tilt_x_deg"))?;
                }
                if let Some(v) = aim.get("roll_y_deg").filter(|v| !v.is_null()) {
                    slot.aim.roll_y_deg =
                        parse_finite_f32(v, &format!("mics[{mi}].aim.roll_y_deg"))?;
                }
                if let Some(v) = aim.get("heading_z_deg").filter(|v| !v.is_null()) {
                    slot.aim.heading_z_deg =
                        parse_finite_f32(v, &format!("mics[{mi}].aim.heading_z_deg"))?;
                }
                if let Some(v) = aim.get("follow_source").filter(|v| !v.is_null()) {
                    slot.aim.follow_source = v.as_bool().ok_or_else(|| {
                        TauriError::invalid(format!("mics[{mi}].aim.follow_source must be boolean"))
                    })?;
                }
            }
            if let Some(en_val) = mv.get("enabled").filter(|v| !v.is_null()) {
                slot.enabled = en_val.as_bool().ok_or_else(|| {
                    TauriError::invalid(format!("mics[{mi}].enabled must be bool"))
                })?;
            }
            parsed.push(slot);
        }
        rig.mics = parsed;
    }
    if let Some(sel_val) = cfg.get("selected_mic").filter(|v| !v.is_null()) {
        rig.selected_mic = parse_usize_u64(sel_val, "selected_mic")?;
    }
    rig.validate(sources.len(), mics.len(), surfaces.len())
        .map_err(|e| TauriError::invalid(e.to_string()))?;
    rig.clamp_all();
    Ok(rig)
}

fn load_sibling_render_instructions(cues_path: &Path) -> Option<reperform::DryRenderInstructions> {
    let instr_path = cues_path.parent()?.join("render_instructions.json");
    if !instr_path.is_file() {
        return None;
    }
    let file = std::fs::File::open(instr_path).ok()?;
    serde_json::from_reader(file).ok()
}

/// Delegate note summarization and transition evidence extraction strictly to
/// `vectracraft_mono::reperform::Performance` (zero duplicate math in `src-tauri`).
fn summarize_cues_via_core(
    cues: serde_json::Value,
    cues_json_path: Option<&Path>,
) -> (serde_json::Value, serde_json::Value) {
    match serde_json::from_value::<Performance>(cues) {
        Ok(perf) => {
            let instr = cues_json_path
                .and_then(load_sibling_render_instructions)
                .filter(|i| !i.is_empty());
            (
                serde_json::to_value(perf.summarize_notes_with_instructions(instr.as_ref()))
                    .unwrap_or_else(|_| serde_json::json!([])),
                serde_json::to_value(perf.transition_evidence())
                    .unwrap_or_else(|_| serde_json::json!([])),
            )
        }
        Err(_) => (serde_json::json!([]), serde_json::json!([])),
    }
}

struct RevisionPayloadSpec<'a> {
    verification: serde_json::Value,
    cues: serde_json::Value,
    dry_wav_path: &'a Path,
    cues_json_path: &'a Path,
    active_dry_run_id: Option<String>,
    stage1_base: Option<serde_json::Value>,
}

fn build_session_payload_for_revision(
    rec: &TauriSessionRecord,
    spec: RevisionPayloadSpec<'_>,
    registry: &mut ScopedHandleRegistry,
) -> Result<serde_json::Value, TauriError> {
    let RevisionPayloadSpec {
        mut verification,
        cues,
        dry_wav_path,
        cues_json_path,
        active_dry_run_id,
        stage1_base,
    } = spec;
    let source_handle = registry.register(&rec.source_wav)?;
    let dry_handle = registry.register(dry_wav_path)?;
    let cues_handle = registry.register(cues_json_path)?;

    if let Some(v_obj) = verification.as_object_mut() {
        if let Ok(dry_sha) = sha256_file(dry_wav_path) {
            v_obj.insert(
                "dry_candidate_sha256".into(),
                serde_json::Value::String(dry_sha),
            );
        }
        if let Ok(cues_sha) = sha256_file(cues_json_path) {
            v_obj.insert("cues_sha256".into(), serde_json::Value::String(cues_sha));
        }
    }

    let ab_path = rec.verify_dir.join("ab-original-vs-dry-candidate.wav");
    let ab_handle = if ab_path.exists() {
        registry.register(&ab_path)?
    } else {
        dry_handle.clone()
    };
    let wf_full_path = rec.verify_dir.join("waveforms-full.svg");
    let wf_full = if wf_full_path.exists() {
        registry.register(&wf_full_path)?
    } else {
        String::new()
    };
    let wf_detail_path = rec.verify_dir.join("waveforms-20-27s.svg");
    let wf_detail = if wf_detail_path.exists() {
        Some(registry.register(&wf_detail_path)?)
    } else {
        None
    };
    let sp_full_path = rec.verify_dir.join("spectrograms-full.svg");
    let sp_full = if sp_full_path.exists() {
        registry.register(&sp_full_path)?
    } else {
        String::new()
    };
    let sp_detail_path = rec.verify_dir.join("spectrograms-20-27s.svg");
    let sp_detail = if sp_detail_path.exists() {
        Some(registry.register(&sp_detail_path)?)
    } else {
        None
    };
    let sp_trans_path = rec.verify_dir.join("spectrograms-25-26s.svg");
    let sp_trans = if sp_trans_path.exists() {
        Some(registry.register(&sp_trans_path)?)
    } else {
        None
    };
    let report_md_path = rec.verify_dir.join("report.md");
    let report_markdown = std::fs::read_to_string(&report_md_path).unwrap_or_default();
    let (notes, transition_evidence) = summarize_cues_via_core(cues, Some(cues_json_path));

    Ok(serde_json::json!({
        "id": rec.id,
        "label": rec.label,
        "isReference": rec.is_reference,
        "attribution": if rec.is_reference {
            Some("Built-in deterministic six-note engineering fixture (48 kHz mono)")
        } else {
            None
        },
        "verification": verification,
        "reportMarkdown": report_markdown,
        "files": {
            "sourceWav": source_handle,
            "dryWav": dry_handle,
            "abWav": ab_handle,
            "cuesJson": cues_handle,
            "waveformsFull": wf_full,
            "waveformsDetail": wf_detail,
            "spectrogramsFull": sp_full,
            "spectrogramsDetail": sp_detail,
            "spectrogramsTransition": sp_trans,
        },
        "notes": notes,
        "transitionEvidence": transition_evidence,
        "variants": serde_json::Value::Null,
        "activeDryRunId": active_dry_run_id,
        "headGeneration": rec.head_generation(),
        "stage1Base": stage1_base,
    }))
}

fn build_session_payload(
    rec: &TauriSessionRecord,
    verification: serde_json::Value,
    cues: serde_json::Value,
    registry: &mut ScopedHandleRegistry,
) -> Result<serde_json::Value, TauriError> {
    build_session_payload_for_revision(
        rec,
        RevisionPayloadSpec {
            verification,
            cues,
            dry_wav_path: &rec.dry_wav,
            cues_json_path: &rec.cues_json,
            active_dry_run_id: rec.active_dry_run_id().map(str::to_string),
            stage1_base: None,
        },
        registry,
    )
}

#[derive(Serialize)]
struct PlatformInfo {
    os: &'static str,
    arch: &'static str,
    mobile: bool,
    supports_native_gpui: bool,
    recommended_shell: String,
    gpu_backend: String,
    audio_backend: String,
    app_data_dir: String,
    temp_dir: String,
}

#[derive(Serialize)]
struct DawTargetInfo {
    id: &'static str,
    name: &'static str,
}

#[cfg_attr(feature = "tauri-native", tauri::command)]
fn platform_info(state: State<'_, ManagedAppState>) -> PlatformInfo {
    let caps = platform::current_capabilities();
    let (data_dir, workspace_dir) = state
        .0
        .lock()
        .map(|g| {
            let d = g
                .app_data_dir
                .clone()
                .unwrap_or_else(platform::app_data_dir)
                .display()
                .to_string();
            let w = g.registry.workspace_root().display().to_string();
            (d, w)
        })
        .unwrap_or_else(|_| (caps.app_data_dir.clone(), caps.temp_dir.clone()));
    PlatformInfo {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        mobile: caps.mobile,
        supports_native_gpui: caps.supports_native_gpui,
        recommended_shell: caps.recommended_shell.label().to_string(),
        gpu_backend: caps.gpu_backend,
        audio_backend: caps.audio_backend,
        app_data_dir: data_dir,
        temp_dir: workspace_dir,
    }
}

#[cfg_attr(feature = "tauri-native", tauri::command)]
fn supported_daw_targets() -> Vec<DawTargetInfo> {
    EditorTarget::ALL
        .iter()
        .map(|t| DawTargetInfo {
            id: t.id(),
            name: t.display_name(),
        })
        .collect()
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
fn get_studio_catalogs(_reload: Option<bool>) -> Result<serde_json::Value, TauriError> {
    let source_list = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let source_count = source_list.len();
    let sources: Vec<serde_json::Value> = source_list
        .into_iter()
        .enumerate()
        .map(|(index, s)| {
            serde_json::json!({
                "index": index,
                "id": s.id,
                "name": s.name,
                "category": s.category.label(),
                "family": s.family,
                "symbol": source_symbol_key(s.symbol),
                "published_range_hz": s.published_range_hz,
                "published_fundamental_notes": s.published_fundamental_notes,
                "published_practical_range_hz": s.published_practical_range_hz,
                "spectral_regions": {
                    "body_warmth_hz": s.spectral_regions.body_warmth_hz,
                    "presence_attack_hz": s.spectral_regions.presence_attack_hz,
                    "air_high_hz": s.spectral_regions.air_high_hz,
                    "formants_and_resonances_note": s.spectral_regions.formants_and_resonances_note,
                },
                "published_notes": s.published_notes,
                "source_references": s.source_references,
                "uncertainties": s.uncertainties,
                "radiation_label": s.radiation.label(),
                "radiation_alpha": s.radiation.directivity_alpha(),
                "synthesis_model_hint": s.synthesis_model_hint,
                "capability_descriptor": reperform::describe_source_capability(&s),
                "regen_model": {
                    "model_id": s.regen_model.model_id,
                    "model_label": s.regen_model.model_label,
                    "family_kind": s.regen_model.family_kind.id_str(),
                    "analysis_capability": reperform::source_analysis_capability(&s),
                    "analyzer_label": reperform::source_analysis_capability(&s).analyzer_label(),
                    "capability_descriptor": reperform::describe_source_capability(&s),
                    "description": s.regen_model.description,
                    "physics_constraint": {
                        "attack_ms": s.regen_model.family_kind.physics_constraint().attack_ms,
                        "release_ms": s.regen_model.family_kind.physics_constraint().release_ms,
                        "breath_texture_amount": s.regen_model.family_kind.physics_constraint().breath_texture_amount,
                        "dynamic_brightness_amount": s.regen_model.family_kind.physics_constraint().dynamic_brightness_amount,
                        "harmonic_ceiling_hz": s.regen_model.family_kind.physics_constraint().harmonic_ceiling_hz,
                        "resonance_contour_summary": s.regen_model.family_kind.physics_constraint().resonance_contour_summary,
                        "texture_mechanism": s.regen_model.family_kind.physics_constraint().texture_mechanism,
                        "plausibility_note": s.regen_model.family_kind.physics_constraint().plausibility_note,
                    },
                },
            })
        })
        .collect();

    let mics: Vec<serde_json::Value> = studio_catalog::mic_catalog()
        .into_iter()
        .enumerate()
        .map(|(index, m)| {
            let shared_explanation = m.shared_model_explanation();
            let offaxis_json = m.published_offaxis.as_ref().map(|o| {
                serde_json::json!({
                    "freqs_hz": o.freqs_hz,
                    "atten_90deg_db": o.atten_90deg_db,
                    "atten_180deg_db": o.atten_180deg_db,
                })
            });
            serde_json::json!({
                "index": index,
                "id": m.id,
                "brand": m.brand,
                "model": m.model,
                "source_url": m.source_url,
                "transducer": m.transducer.label(),
                "default_pattern": pattern_key(m.pattern),
                "default_pattern_label": m.pattern.label(),
                "published_type": m.published_type,
                "published_patterns": m.published_patterns,
                "published_curves": m.published_curves,
                "published_primary_curve": m.published_primary_curve,
                "published_fr_points": m.published_fr_points,
                "published_offaxis": offaxis_json,
                "published_range_text": m.published_range_text,
                "published_range_hz": m.published_range_hz,
                "published_sensitivity_dbv": m.published_sensitivity_dbv,
                "published_self_noise_dba": m.published_self_noise_dba,
                "published_max_spl_db": m.published_max_spl_db,
                "published_impedance_ohm": m.published_impedance_ohm,
                "published_released_year": m.published_released_year,
                "published_measurement_dist_cm": m.published_measurement_dist_cm,
                "published_power": m.published_power,
                "source_document": m.source_document,
                "uncertainties": m.uncertainties,
                "renderer_profile_id": m.renderer_profile.id(),
                "renderer_profile_description": m.renderer_profile.description(),
                "curve_provenance": m.curve_provenance,
                "published_notes": m.published_notes,
                "shared_model_explanation": shared_explanation,
            })
        })
        .collect();

    let surfaces: Vec<serde_json::Value> = studio_catalog::surface_catalog()
        .into_iter()
        .enumerate()
        .map(|(index, s)| {
            serde_json::json!({
                "index": index,
                "id": s.id,
                "name": s.name,
                "category": s.category,
                "material_type": s.material_type,
                "thickness_mm": s.thickness_mm,
                "assembly": s.assembly,
                "incidence": s.incidence,
                "standard": s.standard,
                "response_kind": s.response_kind,
                "raw_absorption_6band": s.absorption_6band,
                "effective_absorption_6band": s.effective_absorption(),
                "pressure_reflectance_6band": s.pressure_reflectance(),
                "mean_reflectance": s.mean_reflectance(),
                "biot": {
                    "porosity": s.biot.porosity,
                    "airflow_resistivity_pa_s_m2": s.biot.airflow_resistivity_pa_s_m2,
                    "tortuosity": s.biot.tortuosity,
                    "vcl_um": s.biot.vcl_um,
                    "tcl_um": s.biot.tcl_um,
                    "standard_ref": s.biot.standard_ref,
                    "status": s.biot.status,
                },
                "provenance": s.provenance,
                "notes": s.notes,
                "uncertainties": s.uncertainties,
            })
        })
        .collect();

    let presets: Vec<serde_json::Value> = studio_catalog::RoomPreset::ALL
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "key": room_preset_key(p),
                "label": p.label(),
                "dimensions_m": p.dimensions_m(),
                "default_surface_faces": p.default_surface_faces(),
            })
        })
        .collect();

    let patterns: Vec<serde_json::Value> = studio_catalog::Pattern::ALL
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "key": pattern_key(p),
                "label": p.label(),
                "alpha": p.alpha(),
            })
        })
        .collect();

    Ok(serde_json::json!({
        "bands_hz": studio_catalog::BANDS_HZ,
        "face_labels": studio_catalog::FACE_LABELS,
        "sources": sources,
        "mics": mics,
        "surfaces": surfaces,
        "room_presets": presets,
        "patterns": patterns,
        "loose_profiles": reference_profiles::loose_profile_library(),
        "catalog_provenance": {
            "engine": "vectracraft-mono::studio_catalog (Native Tauri 2 Rust IPC)",
            "source_count": source_count,
            "mic_count": studio_catalog::mic_catalog().len(),
            "surface_count": studio_catalog::surface_catalog().len(),
        }
    }))
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
fn analyze_studio_rig(rig_config: serde_json::Value) -> Result<serde_json::Value, TauriError> {
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let mics = studio_catalog::mic_catalog();
    let surfaces = studio_catalog::surface_catalog();
    let rig = parse_studio_rig_config(&rig_config, &sources, &mics, &surfaces)?;
    let analysis = acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
    serde_json::to_value(analysis).map_err(|e| TauriError::internal(e.to_string()))
}

async fn run_blocking_cancellable<T, F>(
    state: &State<'_, ManagedAppState>,
    job_id: Option<&str>,
    f: F,
) -> Result<T, TauriError>
where
    T: Send + 'static,
    F: FnOnce(Option<Arc<AtomicBool>>) -> Result<T, TauriError> + Send + 'static,
{
    let reg = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.register_job_token(job_id)?
    };
    let (jid, token) = match reg {
        Some((id, tok)) => (Some(id), Some(tok)),
        None => (None, None),
    };
    let tok_for_task = token.clone();
    let join_res = spawn_blocking_worker(move || {
        if is_job_cancelled(&tok_for_task) {
            return Err(TauriError::cancelled("Job cancelled before execution."));
        }
        f(tok_for_task)
    })
    .await;

    if let Ok(mut guard) = state.0.lock() {
        guard.finish_job_token(jid.as_deref());
    }
    let inner =
        join_res.map_err(|e| TauriError::internal(format!("Background worker failed: {e}")))?;
    if is_job_cancelled(&token) {
        return Err(TauriError::cancelled("Job cancelled."));
    }
    inner
}

#[cfg_attr(feature = "tauri-native", tauri::command(rename_all = "camelCase"))]
async fn load_reference_session(
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let session_id = "slow-solo-ref".to_string();
    let workspace_root = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        if guard.ensure_session_rehydrated(&session_id) {
            let state_ref = &mut *guard;
            if let Some(existing) = state_ref.sessions.get(&session_id) {
                let verify_path = existing.verify_dir.join("verification.json");
                if verify_path.is_file() && existing.cues_json.is_file() {
                    if let (Ok(v_file), Ok(c_file)) = (
                        std::fs::File::open(&verify_path),
                        std::fs::File::open(&existing.cues_json),
                    ) {
                        if let (Ok(verification), Ok(cues)) = (
                            serde_json::from_reader(v_file),
                            serde_json::from_reader(c_file),
                        ) {
                            return build_session_payload(
                                existing,
                                verification,
                                cues,
                                &mut state_ref.registry,
                            );
                        }
                    }
                }
            }
        }
        guard.registry.workspace_root().to_path_buf()
    };

    let work_dir = workspace_root.join(&session_id);
    let verify_dir = work_dir.join("verify");
    let source_wav = work_dir.join("reference-six-note.wav");
    let dry_wav = verify_dir.join("dry-candidate.wav");
    let cues_json = verify_dir.join("cues.json");

    let (w_bg, v_bg, s_bg, d_bg, c_bg) = (
        work_dir.clone(),
        verify_dir.clone(),
        source_wav.clone(),
        dry_wav.clone(),
        cues_json.clone(),
    );

    let (verification, cues) = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if !s_bg.exists() {
            ensure_private_dir(&w_bg).map_err(|e| TauriError::internal(e.to_string()))?;
            let (samples, _) = qa::six_note();
            qa::write_wav_new_i16(48_000, &samples, &s_bg)
                .map_err(|e| TauriError::internal(e.to_string()))?;
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Reference session load cancelled."));
        }
        if !d_bg.exists() || !c_bg.exists() || !v_bg.join("verification.json").exists() {
            let _ = std::fs::remove_dir_all(&v_bg);
            qa::guitar_verify(&s_bg, &v_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Reference session load cancelled."));
        }
        let verification: serde_json::Value = serde_json::from_reader(
            std::fs::File::open(v_bg.join("verification.json"))
                .map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        let cues: serde_json::Value = serde_json::from_reader(
            std::fs::File::open(&c_bg).map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((verification, cues))
    })
    .await?;

    let rec = new_tauri_session_record(
        session_id,
        "Built-in Six-Note Reference (48 kHz mono)".to_string(),
        true,
        source_wav,
        verify_dir,
        work_dir,
        dry_wav,
        cues_json,
    );
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let payload = build_session_payload(&rec, verification, cues, &mut guard.registry)?;
    guard.insert_session(rec)?;
    Ok(payload)
}

#[path = "tauri_render_and_export_commands.rs"]
mod tauri_render_and_export_commands;
pub(crate) use tauri_render_and_export_commands::*;

#[path = "tauri_vector_and_session_commands.rs"]
mod tauri_vector_and_session_commands;
pub(crate) use tauri_vector_and_session_commands::*;

#[cfg(feature = "tauri-native")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(err) = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir().ok();
            let stable_base = data_dir
                .clone()
                .or_else(|| app.path().app_cache_dir().ok())
                .unwrap_or_else(platform::temp_dir);
            let workspace_root = stable_base.join("sessions");
            app.manage(ManagedAppState(Mutex::new(TauriAppState::with_dirs(
                workspace_root,
                data_dir,
            ))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            platform_info,
            supported_daw_targets,
            get_studio_catalogs,
            get_book_priors_catalog,
            analyze_studio_rig,
            load_reference_session,
            import_wav,
            mount_external_library,
            rerecord_equal_depth_take,
            flatten_vector_layers,
            unflatten_vector_layers,
            get_reference_shape,
            analyze_layers,
            render_cues,
            regenerate_source,
            dry_region_edit,
            render_vector_slider_mix,
            pipeline_render,
            repair_gap,
            render_variants,
            generate_technical_report,
            export_technical_report,
            export_daw_interchange,
            activate_dry_revision,
            restore_session,
            get_settings,
            save_settings,
            reset_settings,
            check_updates,
            run_update_action,
            read_scoped_media,
            get_help_doc,
            get_take_measurement,
            cancel_job,
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("error while running VectraCraft Tauri shell: {err}");
    }
}

#[cfg(not(feature = "tauri-native"))]
pub fn run_headless_contract_probe() {
    let probe_dir = platform::temp_dir().join("vectracraft-headless-probe");
    let managed = ManagedAppState(Mutex::new(TauriAppState::with_dirs(
        probe_dir.clone(),
        Some(probe_dir.clone()),
    )));
    let state_view = State { inner: &managed };
    let _ = platform_info(state_view);
    let _ = std::fs::remove_dir_all(&probe_dir);
    let _ = (
        supported_daw_targets,
        get_studio_catalogs,
        get_book_priors_catalog,
        analyze_studio_rig,
        load_reference_session,
        import_wav,
        mount_external_library,
        rerecord_equal_depth_take,
        flatten_vector_layers,
        unflatten_vector_layers,
        get_reference_shape,
        analyze_layers,
        render_cues,
        regenerate_source,
        dry_region_edit,
        render_vector_slider_mix,
        pipeline_render,
        repair_gap,
        render_variants,
        generate_technical_report,
        export_technical_report,
        export_daw_interchange,
        activate_dry_revision,
        restore_session,
        get_settings,
        save_settings,
        reset_settings,
        check_updates,
        run_update_action,
        read_scoped_media,
        get_help_doc,
        get_take_measurement,
        cancel_job,
    );
}

#[cfg(not(feature = "tauri-native"))]
pub fn run() {
    run_headless_contract_probe();
}

#[cfg(test)]
mod tests {
    use super::*;
    use vectracraft_mono::{
        pipeline::write_wav_f32_atomic_with_hash, reperform::NoteEditPatch, report_export,
    };

    fn test_session_record(id: &str) -> TauriSessionRecord {
        new_tauri_session_record(
            id.into(),
            "Test".into(),
            false,
            PathBuf::from("/tmp/src.wav"),
            PathBuf::from("/tmp/v"),
            PathBuf::from("/tmp/w"),
            PathBuf::from("/tmp/dry.wav"),
            PathBuf::from("/tmp/cues.json"),
        )
    }

    #[test]
    fn m15_scoped_handle_registry_rejects_raw_paths_and_out_of_scope_files() {
        let root = std::env::temp_dir().join(format!("sc_tauri_scope_{}", std::process::id()));
        let outside =
            std::env::temp_dir().join(format!("sc_tauri_outside_{}.wav", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let inside = root.join("take.wav");
        std::fs::write(&inside, b"RIFF").unwrap();
        std::fs::write(&outside, b"SECRET").unwrap();

        let mut reg = ScopedHandleRegistry::new(root.clone());
        let handle = reg.register(&inside).unwrap();
        assert!(handle.starts_with("tauri-media://"));
        assert!(reg.resolve(&handle).is_ok());

        // Direct host paths must be rejected
        assert!(reg.resolve(&inside.display().to_string()).is_err());
        assert!(reg.resolve("/etc/passwd").is_err());
        // Registering file outside workspace root must be rejected
        assert!(reg.register(&outside).is_err());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(&outside);
    }

    #[test]
    fn h13_parse_studio_rig_config_rejects_empty_mics_and_oob_selected_mic() {
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = studio_catalog::mic_catalog();
        let surfaces = studio_catalog::surface_catalog();

        let empty_mics = serde_json::json!({ "mics": [] });
        assert!(parse_studio_rig_config(&empty_mics, &sources, &mics, &surfaces).is_err());

        let oob_sel = serde_json::json!({
            "mics": [{ "label": "Mic 1", "catalog_index": 0, "enabled": true }],
            "selected_mic": 99
        });
        assert!(parse_studio_rig_config(&oob_sel, &sources, &mics, &surfaces).is_err());
    }

    #[test]
    fn h5_strict_run_resolution_rejects_unknown_and_evicted_run_ids() {
        let mut rec = test_session_record("s1");
        rec.mark_evicted_cues_for_test("cues-old");
        rec.mark_evicted_pipeline_for_test("pipe-old");

        assert_eq!(
            rec.resolve_cues_run(Some("unknown")).unwrap_err().code,
            "ARTIFACT_NOT_FOUND"
        );
        assert_eq!(
            rec.resolve_cues_run(Some("cues-old")).unwrap_err().code,
            "ARTIFACT_EXPIRED"
        );
        assert_eq!(
            rec.resolve_pipeline_run(Some("pipe-old")).unwrap_err().code,
            "ARTIFACT_EXPIRED"
        );
    }

    #[test]
    fn h06_pipeline_parent_lineage_rejects_mismatched_dry_revision() {
        let mut rec = test_session_record("s-lineage");
        rec.record_cues_run(
            "dry-a".into(),
            PathBuf::from("/tmp/dry-a.wav"),
            PathBuf::from("/tmp/cues-a.json"),
        );
        rec.record_cues_run(
            "dry-b".into(),
            PathBuf::from("/tmp/dry-b.wav"),
            PathBuf::from("/tmp/cues-b.json"),
        );
        rec.record_pipeline_run(
            "pipe-from-a".into(),
            Some("dry-a"),
            PathBuf::from("/tmp/pipe-a.wav"),
        );
        rec.record_pipeline_run(
            "pipe-from-base".into(),
            None,
            PathBuf::from("/tmp/pipe-base.wav"),
        );

        assert!(rec
            .resolve_pipeline_run_for_dry(Some("pipe-from-a"), Some("dry-a"))
            .is_ok());
        assert_eq!(
            rec.resolve_pipeline_run_for_dry(Some("pipe-from-a"), Some("dry-b"))
                .unwrap_err()
                .code,
            "ARTIFACT_LINEAGE_MISMATCH"
        );
        // Empty cues_run_id normalizes to "baseline" and rejects pipeline built from "dry-a"
        assert_eq!(
            rec.resolve_pipeline_run_for_dry(Some("pipe-from-a"), Some(""))
                .unwrap_err()
                .code,
            "ARTIFACT_LINEAGE_MISMATCH"
        );
        assert!(rec
            .resolve_pipeline_run_for_dry(Some("pipe-from-base"), Some(""))
            .is_ok());
    }

    #[test]
    fn h06_pinned_dry_revision_survives_lru_eviction() {
        let mut rec = test_session_record("s-pin");
        rec.record_cues_run(
            "dry-pinned".into(),
            PathBuf::from("/tmp/dp.wav"),
            PathBuf::from("/tmp/cp.json"),
        );
        rec.pin_dry_run("dry-pinned");
        for i in 0..(MAX_RUNS_PER_SESSION + 5) {
            let rid = format!("dry-{i}");
            rec.record_cues_run(
                rid,
                PathBuf::from("/tmp/d.wav"),
                PathBuf::from("/tmp/c.json"),
            );
        }
        assert!(rec.resolve_cues_run(Some("dry-pinned")).is_ok());
    }

    #[test]
    fn bounded_report_runs_evict_oldest_entries_and_exports() {
        let mut rec = test_session_record("s-rep");
        for i in 0..(MAX_RUNS_PER_SESSION + 3) {
            let rid = format!("rep-{i}");
            rec.record_report_run(
                rid,
                PathBuf::from(format!("/tmp/nonexistent-{i}/report.json")),
            );
        }
        assert_eq!(rec.report_runs_len(), MAX_RUNS_PER_SESSION);
        assert!(!rec.has_report_run("rep-0"));
        assert!(rec.has_report_run(&format!("rep-{}", MAX_RUNS_PER_SESSION + 2)));
    }

    #[test]
    fn r02_note_edit_patch_accepts_frontend_level_scale_and_re_picks() {
        let patch: NoteEditPatch = serde_json::from_value(serde_json::json!({
            "index": 2,
            "level_scale": 1.35,
            "re_picks": [{ "offset_s": 0.12, "strength": 0.65 }]
        }))
        .expect("deserialize frontend NoteEditPatch");
        assert_eq!(patch.index, 2);
        assert_eq!(patch.level_scale, Some(1.35));
        let strikes = patch.re_picks.expect("re_picks");
        assert_eq!(strikes.len(), 1);
        assert!((strikes[0].offset_s - 0.12).abs() < 1e-9);
    }

    #[test]
    fn f04_tauri_session_manifest_rehydrates_after_restart_and_resolves_exact_revision() {
        let root = std::env::temp_dir().join(format!("sc_tauri_f04_{}", next_uid("t")));
        let _ = std::fs::remove_dir_all(&root);
        let work_dir = root.join("upload-rehydrate");
        let verify_dir = work_dir.join("verify");
        let reg_dir = work_dir.join("region-runs").join("reg-edited");
        std::fs::create_dir_all(&verify_dir).unwrap();
        std::fs::create_dir_all(&reg_dir).unwrap();

        let source_wav = work_dir.join("source.wav");
        let base_dry = verify_dir.join("dry-candidate.wav");
        let base_cues = verify_dir.join("cues.json");
        let edited_dry = reg_dir.join("edited-dry.wav");
        std::fs::write(&source_wav, b"RIFF-SRC").unwrap();
        std::fs::write(&base_dry, b"RIFF-BASE-DRY").unwrap();
        std::fs::write(&base_cues, br#"{"notes":[]}"#).unwrap();
        std::fs::write(&edited_dry, b"RIFF-EDITED-DRY").unwrap();
        std::fs::write(
            verify_dir.join("verification.json"),
            br#"{"dry_candidate_sha256":"stale","cues_sha256":"stale"}"#,
        )
        .unwrap();

        {
            let mut state = TauriAppState::with_dirs(root.clone(), None);
            let mut rec = new_tauri_session_record(
                "upload-rehydrate".into(),
                "Restart Test".into(),
                false,
                source_wav,
                verify_dir,
                work_dir.clone(),
                base_dry,
                base_cues.clone(),
            );
            rec.record_cues_run("reg-edited".into(), edited_dry.clone(), base_cues);
            rec.sync_retained_pins(Some(vec!["reg-edited".into()]));
            state
                .insert_session(rec)
                .expect("persist and insert session");
        }

        // Simulate full restart with fresh TauriAppState pointing at the same stable workspace root
        let mut restarted = TauriAppState::with_dirs(root.clone(), None);
        let rec = restarted
            .sessions
            .get("upload-rehydrate")
            .expect("session rehydrated across restart");
        assert_eq!(rec.active_dry_run_id(), Some("reg-edited"));
        assert_eq!(rec.head_generation(), 2);
        let (resolved_dry, resolved_cues) = rec.resolve_cues_run(Some("reg-edited")).unwrap();
        assert_eq!(resolved_dry, std::fs::canonicalize(&edited_dry).unwrap());
        assert!(rec.resolve_cues_run(Some("missing-rev")).is_err());

        let verification: serde_json::Value = serde_json::json!({"dry_candidate_sha256": "old"});
        let cues: serde_json::Value = serde_json::json!({"notes": []});
        let rec_clone_id = rec.id.clone();
        let state_ref = &mut restarted;
        let rec_ref = state_ref.sessions.get(&rec_clone_id).unwrap();
        let payload = build_session_payload_for_revision(
            rec_ref,
            RevisionPayloadSpec {
                verification,
                cues,
                dry_wav_path: &resolved_dry,
                cues_json_path: &resolved_cues,
                active_dry_run_id: Some("reg-edited".into()),
                stage1_base: None,
            },
            &mut state_ref.registry,
        )
        .unwrap();
        assert_eq!(
            payload["verification"]["dry_candidate_sha256"].as_str(),
            Some(digest::sha256(b"RIFF-EDITED-DRY").as_str())
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn f05_f10_head_generation_guard_and_live_cancellation_token() {
        let mut rec = test_session_record("s-gen");
        assert!(rec.check_expected_head_generation(Some(1)).is_ok());
        rec.record_cues_run(
            "rev-1".into(),
            PathBuf::from("/tmp/r1.wav"),
            PathBuf::from("/tmp/c1.json"),
        );
        assert_eq!(rec.head_generation(), 2);
        assert_eq!(
            rec.check_expected_head_generation(Some(1))
                .unwrap_err()
                .code,
            "REVISION_SUPERSEDED"
        );

        let mut app = TauriAppState::new();
        struct TempRootGuard(PathBuf);
        impl Drop for TempRootGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _temp_guard = TempRootGuard(app.registry.workspace_root().to_path_buf());
        let (_, tok) = app
            .register_job_token(Some("job-cancel-test"))
            .unwrap()
            .unwrap();
        assert!(!tok.load(Ordering::SeqCst));
        app.record_cancelled_job("job-cancel-test".into());
        assert!(tok.load(Ordering::SeqCst));
        assert_eq!(
            app.register_job_token(Some("job-cancel-test"))
                .unwrap_err()
                .code,
            "JOB_CANCELLED"
        );
    }

    #[test]
    fn a05_a07_two_phase_restore_rejects_corrupted_disk_revision_before_mutating_state() {
        let root = std::env::temp_dir().join(format!("sc_tauri_a07_{}", next_uid("t")));
        let _ = std::fs::remove_dir_all(&root);
        let work_dir = root.join("sess-a07");
        let verify_dir = work_dir.join("verify");
        let bad_dir = work_dir.join("cues-runs").join("corrupt-run");
        std::fs::create_dir_all(&verify_dir).unwrap();
        std::fs::create_dir_all(&bad_dir).unwrap();

        let src_wav = work_dir.join("source.wav");
        let base_dry = verify_dir.join("dry-candidate.wav");
        let base_cues = verify_dir.join("cues.json");
        let phrase: Vec<f32> = qa::six_note()
            .0
            .into_iter()
            .take(4800)
            .map(|s| f32::from(s) / 32768.0)
            .collect();
        write_wav_f32_atomic_with_hash(&src_wav, 48_000, &phrase).unwrap();
        write_wav_f32_atomic_with_hash(&base_dry, 48_000, &phrase).unwrap();
        let perf = reperform::analyze_guitar(&phrase, 48_000).unwrap();
        report_export::atomic_write_bytes(&base_cues, &serde_json::to_vec(&perf).unwrap()).unwrap();
        report_export::atomic_write_bytes(
            &verify_dir.join("verification.json"),
            br#"{"dry_candidate_sha256":"ok","cues_sha256":"ok"}"#,
        )
        .unwrap();

        let bad_wav = bad_dir.join("dry.wav");
        std::fs::write(&bad_wav, b"CORRUPT_WAV_BYTES").unwrap();

        let mut rec = new_tauri_session_record(
            "sess-a07".into(),
            "Two-Phase Restore".into(),
            false,
            src_wav,
            verify_dir,
            work_dir,
            base_dry,
            base_cues.clone(),
        );
        rec.record_cues_run("corrupt-run".into(), bad_wav, base_cues);
        rec.activate_dry_revision(None, Some(2), None)
            .expect("activate baseline");
        let gen_before = rec.head_generation();
        assert_eq!(rec.active_dry_run_id(), None);

        let prepared = rec
            .prepare_restore(Some("corrupt-run"), None, true, Some(gen_before))
            .expect("phase 1 prepare succeeds without touching disk");
        assert_eq!(rec.head_generation(), gen_before);
        let err = prepared
            .validate_on_disk(true)
            .expect_err("phase 2 off-lock disk validation must reject corrupt WAV");
        assert_eq!(err.code, "ARTIFACT_CORRUPT");
        assert_eq!(rec.active_dry_run_id(), None);
        assert_eq!(rec.head_generation(), gen_before);

        let _ = std::fs::remove_dir_all(&root);
    }
}
