// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Tauri 2 mobile-only shell (Android and iOS) over the canonical `spectracraft-mono` Rust core.
//!
//! Audit H1, H5, H13, H14, H15, M10, M15:
//! - Executes the entire SpectraCraft workstation workflow natively via Tauri IPC with ZERO Node/Express bridge.
//! - Keeps all audio DSP, Stage 1 physics, blind Before/After reporting, settings persistence,
//!   and DAW interchange strictly inside `spectracraft-mono`.
//! - Enforces a least-privilege capability boundary via `ScopedHandleRegistry`: the WebView only
//!   receives opaque `tauri-media://<id>` handles confined to the app-owned session workspace and
//!   cannot read arbitrary host filesystem paths.
//! - Rejects unknown/evicted run IDs explicitly without silent baseline fallback (H5).
//! - Validates `StudioRig` inputs before DSP execution (H13) and never fabricates default engine
//!   state in DAW bundles (M10).

use serde::Serialize;
use spectracraft_mono::{
    acoustic_math,
    book_priors::{
        AcousticHdrSolidPipeline, HdrSolidGradingControls, RealtimeSliderParams, SoloVectorStem,
        CATALOG_204,
    },
    capture::DryReviewStatus,
    daw_bridge::{
        export_for_editor_protected, markers_from_performance, vector_stem_tracks_from_cached,
        EditorTarget, ExportBitDepth, InterchangeExportRequest, StemTrack,
    },
    digest, edge,
    equal_depth_canvas::{
        apply_dynamic_velocity_blend, build_locked_two_take_ab_wav_24bit, read_universal_wav,
        rerecord_to_equal_depth_studio_canvas, stream_full_mix_archival_spliced_master,
        EqualDepthConfig, UniversalWav,
    },
    gap,
    ingest_router::{route_incoming_audio_asset, IngestPolicy},
    pipeline::{
        run_post_dry_pipeline, write_wav_f32_atomic_with_hash, PluginSlotConfig,
        PostDryPipelineConfig,
    },
    platform, qa, reference_profiles,
    region_edit::{apply_dry_region_edit, DryRegionEdit},
    reperform::{self, measure_spectral_summary, NoteEditPatch, Performance, VoicingControls},
    report_export,
    session_ledger::{
        DryRevisionMeta, RevisionLedger, RevisionLedgerError, SESSION_MANIFEST_FILENAME,
    },
    settings_store::{SettingsSnapshot, SpectraCraftSettings},
    shape_profile,
    soft_track_rerecorder::rerecord_soft_track_to_24bit_headroom,
    studio_catalog, technical_report, update_manager, vc_codec, workspace,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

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
/// manifest persistence, and all-or-nothing restore directly to `spectracraft_mono::session_ledger::RevisionLedger`.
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
        if clean.is_empty() || clean.contains('/') || clean.contains('\\') || clean.contains("..") {
            return false;
        }
        let candidate = self.registry.workspace_root().join(clean);
        if let Some(rec) = load_tauri_session_manifest(&candidate) {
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
            "spectracraft-tauri-{}-{}",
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
        "SpectraCraft Session".to_string()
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
    let trimmed = clean.trim();
    if trimmed.is_empty() {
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

pub fn parse_studio_rig_config(
    cfg: &serde_json::Value,
    sources: &[studio_catalog::SourceEntry],
    mics: &[studio_catalog::MicEntry],
    surfaces: &[studio_catalog::SurfaceEntry],
) -> Result<studio_catalog::StudioRig, TauriError> {
    let mut rig = studio_catalog::StudioRig::default();
    if let Some(p) = cfg.get("room_preset").and_then(|v| v.as_str()) {
        rig.apply_preset(parse_room_preset(p));
    }
    if let Some(dims) = cfg.get("dimensions_m").and_then(|v| v.as_array()) {
        if dims.len() != 3 {
            return Err(TauriError::invalid(
                "dimensions_m must contain exactly 3 finite numbers",
            ));
        }
        rig.dimensions_m = [
            dims[0]
                .as_f64()
                .ok_or_else(|| TauriError::invalid("dimensions_m[0] must be a number"))?
                as f32,
            dims[1]
                .as_f64()
                .ok_or_else(|| TauriError::invalid("dimensions_m[1] must be a number"))?
                as f32,
            dims[2]
                .as_f64()
                .ok_or_else(|| TauriError::invalid("dimensions_m[2] must be a number"))?
                as f32,
        ];
    }
    if let Some(idx) = cfg.get("source_index").and_then(|v| v.as_u64()) {
        rig.source_index = idx as usize;
    }
    if let Some(off) = cfg.get("source_offset_m").and_then(|v| v.as_array()) {
        if off.len() != 3 {
            return Err(TauriError::invalid(
                "source_offset_m must contain exactly 3 finite numbers",
            ));
        }
        rig.source_offset_m = [
            off[0]
                .as_f64()
                .ok_or_else(|| TauriError::invalid("source_offset_m[0] must be a number"))?
                as f32,
            off[1]
                .as_f64()
                .ok_or_else(|| TauriError::invalid("source_offset_m[1] must be a number"))?
                as f32,
            off[2]
                .as_f64()
                .ok_or_else(|| TauriError::invalid("source_offset_m[2] must be a number"))?
                as f32,
        ];
    }
    if let Some(v) = cfg.get("source_lock_center_xy").and_then(|v| v.as_bool()) {
        rig.source_lock_center_xy = v;
    }
    if let Some(v) = cfg.get("source_lock_height_5ft").and_then(|v| v.as_bool()) {
        rig.source_lock_height_5ft = v;
    }
    if let Some(faces) = cfg.get("surface_faces").and_then(|v| v.as_array()) {
        if faces.len() != 6 {
            return Err(TauriError::invalid(
                "surface_faces must contain exactly 6 surface indices",
            ));
        }
        for (i, f) in faces.iter().enumerate() {
            let sidx = f.as_u64().ok_or_else(|| {
                TauriError::invalid("surface_faces entries must be non-negative integers")
            })?;
            rig.surface_faces[i] = sidx as usize;
        }
    }
    if let Some(t) = cfg.get("temperature_c").and_then(|v| v.as_f64()) {
        rig.temperature_c = t as f32;
    }
    if let Some(mic_arr) = cfg.get("mics").and_then(|v| v.as_array()) {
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
            let mut slot = studio_catalog::MicSlot::sm7_baseline();
            slot.label = mv
                .get("label")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Mic {}", mi + 1));
            if let Some(ci) = mv.get("catalog_index").and_then(|v| v.as_u64()) {
                slot.catalog_index = ci as usize;
            }
            if let Some(ps) = mv.get("pattern_override").and_then(|v| v.as_str()) {
                slot.pattern_override = parse_pattern(ps);
            }
            if let Some(off) = mv.get("offset_m").and_then(|v| v.as_array()) {
                if off.len() != 3 {
                    return Err(TauriError::invalid(
                        "mic offset_m must contain exactly 3 finite numbers",
                    ));
                }
                slot.offset_m =
                    [
                        off[0].as_f64().ok_or_else(|| {
                            TauriError::invalid("mic offset_m[0] must be a number")
                        })? as f32,
                        off[1].as_f64().ok_or_else(|| {
                            TauriError::invalid("mic offset_m[1] must be a number")
                        })? as f32,
                        off[2].as_f64().ok_or_else(|| {
                            TauriError::invalid("mic offset_m[2] must be a number")
                        })? as f32,
                    ];
            }
            if let Some(aim) = mv.get("aim") {
                slot.aim.tilt_x_deg = aim
                    .get("tilt_x_deg")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                slot.aim.roll_y_deg = aim
                    .get("roll_y_deg")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                slot.aim.heading_z_deg = aim
                    .get("heading_z_deg")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                slot.aim.follow_source = aim
                    .get("follow_source")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
            }
            if let Some(en) = mv.get("enabled").and_then(|v| v.as_bool()) {
                slot.enabled = en;
            }
            parsed.push(slot);
        }
        rig.mics = parsed;
    }
    if let Some(sel) = cfg.get("selected_mic").and_then(|v| v.as_u64()) {
        rig.selected_mic = sel as usize;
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
/// `spectracraft_mono::reperform::Performance` (zero duplicate math in `src-tauri`).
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

#[tauri::command]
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

#[tauri::command]
fn supported_daw_targets() -> Vec<DawTargetInfo> {
    EditorTarget::ALL
        .iter()
        .map(|t| DawTargetInfo {
            id: t.id(),
            name: t.display_name(),
        })
        .collect()
}

#[tauri::command(rename_all = "camelCase")]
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
            "engine": "spectracraft-mono::studio_catalog (Native Tauri 2 Rust IPC)",
            "source_count": source_count,
            "mic_count": studio_catalog::mic_catalog().len(),
            "surface_count": studio_catalog::surface_catalog().len(),
        }
    }))
}

#[tauri::command(rename_all = "camelCase")]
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
    let join_res = tauri::async_runtime::spawn_blocking(move || {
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

#[tauri::command(rename_all = "camelCase")]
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

#[tauri::command(rename_all = "camelCase")]
async fn import_wav(
    file_name: String,
    wav_bytes: Vec<u8>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if wav_bytes.len() < 44 || wav_bytes.len() > MAX_UPLOAD_WAV_BYTES {
        return Err(TauriError::invalid(
            "WAV payload must be between 44 bytes and 64 MiB.",
        ));
    }
    if &wav_bytes[0..4] != b"RIFF" || &wav_bytes[8..12] != b"WAVE" {
        return Err(TauriError::invalid(
            "Uploaded file is not a valid RIFF/WAVE audio file.",
        ));
    }
    let display_name = sanitize_display_filename(&file_name);
    let session_id = next_uid("upload");

    let workspace_root = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.registry.workspace_root().to_path_buf()
    };
    let work_dir = workspace_root.join(&session_id);
    let verify_dir = work_dir.join("verify");
    let source_wav = work_dir.join("source.wav");
    let dry_wav = verify_dir.join("dry-candidate.wav");
    let cues_json = verify_dir.join("cues.json");

    let (w_bg, v_bg, s_bg, c_bg) = (
        work_dir.clone(),
        verify_dir.clone(),
        source_wav.clone(),
        cues_json.clone(),
    );

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        ensure_private_dir(&w_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        write_private_file(&s_bg, &wav_bytes, true)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            let _ = std::fs::remove_dir_all(&w_bg);
            return Err(TauriError::cancelled("WAV import cancelled."));
        }
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let default_src = studio_catalog::default_unspecified_source_index(&sources);
        if let Err(err) = qa::verify_for_source(&s_bg, &v_bg, Some(default_src)) {
            let _ = std::fs::remove_dir_all(&w_bg);
            return Err(TauriError::invalid(format!(
                "Rust analysis rejected this WAV: {}",
                sanitize_tauri_error(err)
            )));
        }
        if is_job_cancelled(&cancel) {
            let _ = std::fs::remove_dir_all(&w_bg);
            return Err(TauriError::cancelled("WAV import cancelled."));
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
    .await;

    let (verification, cues) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&work_dir);
            return Err(e);
        }
    };

    let rec = new_tauri_session_record(
        session_id,
        display_name,
        false,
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

#[tauri::command(rename_all = "camelCase")]
fn get_reference_shape(
    session_id: String,
    source_index: usize,
    cues_run_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (source_wav, cues_path) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (_dry, cues_path) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (rec.source_wav.clone(), cues_path)
    };
    let (spec, samples) =
        qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
    let perf: Performance = serde_json::from_reader(
        std::fs::File::open(&cues_path).map_err(|e| TauriError::internal(e.to_string()))?,
    )
    .map_err(|e| TauriError::internal(e.to_string()))?;
    perf.validate_source_free_packet().map_err(|e| {
        TauriError::invalid(format!("Cue packet failed source-free validation: {e}"))
    })?;
    let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
    let selected = studio_catalog::get_validated_source(&sources, source_index)
        .map_err(TauriError::invalid)?;
    let shape =
        shape_profile::extract_reference_shape(&samples, spec.sample_rate, &perf, Some(selected))
            .map_err(|e| TauriError::internal(e.to_string()))?;
    serde_json::to_value(shape).map_err(|e| TauriError::internal(e.to_string()))
}

#[tauri::command(rename_all = "camelCase")]
async fn analyze_layers(
    session_id: String,
    start_s: f64,
    end_s: f64,
    faint_ridges: bool,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !start_s.is_finite() || !end_s.is_finite() {
        return Err(TauriError::invalid(
            "start_s and end_s must be finite numbers.",
        ));
    }
    let run_id = next_uid("lay");
    let (source_wav, layer_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        (
            rec.source_wav.clone(),
            rec.work_dir.join("layers").join(&run_id),
        )
    };
    let layer_dir_bg = layer_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        ensure_private_dir(&layer_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;

        let (spec, full) =
            qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if spec.channels != 1 {
            return Err(TauriError::invalid("Expected mono WAV for layer analysis"));
        }
        let rate = spec.sample_rate;
        let total_dur = full.len() as f64 / rate as f64;
        let clamped_start = start_s.clamp(0.0, total_dur);
        let clamped_end = end_s.clamp(clamped_start, (clamped_start + 29.5).min(total_dur));
        let s0 = (clamped_start * rate as f64).floor() as usize;
        let s1 = ((clamped_end * rate as f64).ceil() as usize).min(full.len());
        if s1.saturating_sub(s0) < (rate as f64 * 0.2) as usize {
            return Err(TauriError::invalid(
                "Selected layer window must be at least 0.2 seconds.",
            ));
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Layer analysis cancelled."));
        }
        let slice = &full[s0..s1];
        let packet = edge::analyze(
            slice,
            rate,
            edge::Options {
                faint: faint_ridges,
                ..Default::default()
            },
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Layer analysis cancelled."));
        }
        let rendered =
            workspace::render(&packet, 734).map_err(|e| TauriError::internal(e.to_string()))?;
        let gain = rendered.headroom(&[]);

        let stem_specs: [(&str, &str, &str, &str); 4] = [
            (
                "pitch",
                "pitch",
                "Pitch",
                "Tracked tonal fundamentals & harmonic contour",
            ),
            (
                "ring",
                "ringing",
                "Ringing",
                "Sustained body resonance and decay tail",
            ),
            (
                "texture",
                "texture",
                "Texture",
                "Broadband surface & residual articulation",
            ),
            (
                "accent",
                "breath_accent",
                "Breath / Accent",
                "Attack transients & breath bursts",
            ),
        ];
        let mut written_stems = Vec::with_capacity(4);
        for ((file_slug, id, label, desc), stem) in stem_specs.iter().zip(&rendered.stems) {
            let out_wav = layer_dir_bg.join(format!("{file_slug}.wav"));
            let scaled: Vec<f32> = stem.iter().map(|v| v * gain).collect();
            write_wav_f32_atomic_with_hash(&out_wav, rate, &scaled)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            written_stems.push((*id, *label, *desc, out_wav));
        }
        let mix: Vec<f32> = rendered
            .mix(&Default::default())
            .map_err(|e| TauriError::internal(e.to_string()))?
            .into_iter()
            .map(|v| v * gain)
            .collect();
        let mix_wav = layer_dir_bg.join("mix.wav");
        write_wav_f32_atomic_with_hash(&mix_wav, rate, &mix)
            .map_err(|e| TauriError::internal(e.to_string()))?;

        let analysis_json_path = layer_dir_bg.join("analysis.json");
        let analysis_bytes =
            serde_json::to_vec_pretty(&packet).map_err(|e| TauriError::internal(e.to_string()))?;
        report_export::atomic_write_bytes(&analysis_json_path, &analysis_bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((
            s0 as f64 / rate as f64,
            s1 as f64 / rate as f64,
            written_stems,
            mix_wav,
            analysis_json_path,
        ))
    })
    .await;

    let (actual_start, actual_end, written_stems, mix_wav, analysis_json_path) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&layer_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let mut stems = Vec::with_capacity(4);
    for (id, label, desc, out_wav) in written_stems {
        let h = guard.registry.register(&out_wav)?;
        stems.push(serde_json::json!({
            "id": id,
            "label": label,
            "description": desc,
            "url": h,
        }));
    }
    let mix_handle = guard.registry.register(&mix_wav)?;
    let analysis_handle = guard.registry.register(&analysis_json_path)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "startS": actual_start,
        "endS": actual_end,
        "faintRidges": faint_ridges,
        "mixUrl": mix_handle,
        "analysisJsonUrl": analysis_handle,
        "stems": stems,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `patches`, `cuesRunId`, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "camelCase")]
async fn render_cues(
    session_id: String,
    patches: Vec<NoteEditPatch>,
    cues_run_id: Option<String>,
    source_index: Option<usize>,
    voicing: Option<serde_json::Value>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (base_cues_path, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec.check_expected_head_generation(expected_head_generation)?;
        let (_dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (cues, rec.work_dir.clone())
    };

    let run_id = next_uid("cues");
    let run_dir = work_dir.join("cues-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    let parent_run_id =
        RevisionLedger::normalize_run_id(cues_run_id.as_deref()).map(str::to_string);
    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let perf: Performance = serde_json::from_reader(
            std::fs::File::open(&base_cues_path)
                .map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::invalid(e.to_string()))?;
        perf.validate_source_free_packet()
            .map_err(|e| TauriError::invalid(format!("Base cue packet failed source-free validation: {e}")))?;
        let ev_sha = perf
            .evidence_sha256()
            .map_err(|e| TauriError::invalid(format!("Failed to compute Stage-1 evidence digest: {e}")))?;

        let mut instr = match load_sibling_render_instructions(&base_cues_path) {
            Some(existing) if existing.parent_evidence_sha256 == ev_sha => existing,
            _ => reperform::DryRenderInstructions::new(ev_sha.clone()),
        };
        for patch in patches {
            instr
                .upsert_patch(&perf, patch)
                .map_err(|e| TauriError::invalid(e.to_string()))?;
        }
        if !instr.is_empty() {
            instr
                .validate_for(&perf, Some(&ev_sha))
                .map_err(|e| TauriError::invalid(e.to_string()))?;
        }

        let voicing_ctrl: VoicingControls = match voicing {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid voicing payload: {e}")))?,
            _ => VoicingControls::default(),
        };

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Cue render cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let immutable_cues_path = run_dir_bg.join("cues.json");
        let instr_out_path = run_dir_bg.join("render_instructions.json");
        let dry_out_path = run_dir_bg.join("dry.wav");
        let cues_bytes =
            serde_json::to_vec_pretty(&perf).map_err(|e| TauriError::internal(e.to_string()))?;
        report_export::atomic_write_bytes(&immutable_cues_path, &cues_bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        let instr_sha = if !instr.is_empty() {
            let instr_bytes = serde_json::to_vec_pretty(&instr)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            report_export::atomic_write_bytes(&instr_out_path, &instr_bytes)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            Some(digest::sha256(&instr_bytes))
        } else {
            None
        };

        let instr_ref = (!instr.is_empty()).then_some(&instr);
        let dry_sha = if let Some(src_idx) = source_index {
            let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
            let source = studio_catalog::get_validated_source(&sources, src_idx)
                .map_err(TauriError::invalid)?;
            if reperform::source_analysis_capability(source)
                == reperform::SourceAnalysisCapability::Unsupported
            {
                return Err(TauriError::invalid(format!(
                    "Multi-source ensemble '{}' ({}) is outside SpectraCraft's single-source Stage 1 scope; select a solo source profile.",
                    source.name, source.id
                )));
            }
            let samples = perf
                .synthesize_dry_with_instructions(source, &voicing_ctrl, instr_ref, None)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            write_wav_f32_atomic_with_hash(&dry_out_path, perf.rate(), &samples)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256
        } else {
            let mut ephemeral = perf.clone();
            if !instr.is_empty() {
                ephemeral
                    .apply_note_patches(&instr.note_patches)
                    .map_err(|e| TauriError::invalid(e.to_string()))?;
            }
            ephemeral
                .write_dry_wav(&dry_out_path)
                .map_err(|e| TauriError::internal(e.to_string()))?;
            sha256_file(&dry_out_path)?
        };
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Cue render cancelled."));
        }
        let cues_sha = digest::sha256(&cues_bytes);
        let notes = perf.summarize_notes_with_context(&voicing_ctrl, instr_ref);
        Ok((
            dry_out_path,
            immutable_cues_path,
            instr_sha.is_some().then_some(instr_out_path),
            dry_sha,
            cues_sha,
            instr_sha,
            notes,
        ))
    })
    .await;

    let (dry_out_path, immutable_cues_path, instr_path_opt, dry_sha, cues_sha, instr_sha, notes) =
        match bg_res {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&run_dir);
                return Err(e);
            }
        };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let head_gen = {
        let rec = guard
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Err(err) = rec.check_expected_head_generation(expected_head_generation) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        let rollback = rec.rollback_point();
        rec.sync_retained_pins(retained_run_ids);
        rec.record_cues_run_with_meta(
            run_id.clone(),
            dry_out_path.clone(),
            immutable_cues_path.clone(),
            DryRevisionMeta {
                parent_run_id,
                stage1_base_run_id: Some(run_id.clone()),
                is_stage2_edit: false,
                source_index,
                label: Some("Patched Cue Render".into()),
            },
        );
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        rec.head_generation()
    };
    let dry_handle = guard.registry.register(&dry_out_path)?;
    let cues_handle = guard.registry.register(&immutable_cues_path)?;
    let instr_handle = match instr_path_opt {
        Some(ref p) => Some(guard.registry.register(p)?),
        None => None,
    };

    Ok(serde_json::json!({
        "runId": run_id,
        "dryWavUrl": dry_handle,
        "cuesJsonUrl": cues_handle,
        "renderInstructionsJsonUrl": instr_handle,
        "drySha256": dry_sha,
        "cuesSha256": cues_sha,
        "renderInstructionsSha256": instr_sha,
        "headGeneration": head_gen,
        "notes": notes,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `sourceIndex`, `cuesRunId`, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "camelCase")]
async fn regenerate_source(
    session_id: String,
    source_index: usize,
    cues_run_id: Option<String>,
    voicing: Option<serde_json::Value>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (cues_path, source_wav, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec.check_expected_head_generation(expected_head_generation)?;
        let (_dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (cues, rec.source_wav.clone(), rec.work_dir.clone())
    };

    let run_id = next_uid("src");
    let run_dir = work_dir.join("source-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();
    let cues_path_bg = cues_path.clone();
    let source_wav_bg = source_wav.clone();
    let parent_run_id =
        RevisionLedger::normalize_run_id(cues_run_id.as_deref()).map(str::to_string);

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Source regeneration cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_cues = run_dir_bg.join("cues-source.json");
        let prep = qa::prepare_or_reuse_source_performance(
            &source_wav_bg,
            source_index,
            &out_cues,
            Some(&cues_path_bg),
            false,
        )
        .map_err(|e| TauriError::invalid(e.to_string()))?;

        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let source = sources
            .get(prep.source_index)
            .ok_or_else(|| TauriError::internal("Source catalog is empty."))?;
        let voicing_ctrl: VoicingControls = match voicing {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid voicing payload: {e}")))?,
            _ => VoicingControls::default(),
        };

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Source regeneration cancelled."));
        }
        let samples = prep
            .performance
            .synthesize_dry_for_source_with_voicing(source, &voicing_ctrl)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Source regeneration cancelled."));
        }
        let spectral = measure_spectral_summary(&samples, prep.performance.rate());

        let out_wav = run_dir_bg.join("dry-source.wav");
        let sha = write_wav_f32_atomic_with_hash(&out_wav, prep.performance.rate(), &samples)
            .map_err(|e| TauriError::internal(e.to_string()))?
            .sha256;

        Ok((
            out_wav,
            prep.effective_cues_path,
            sha,
            prep.cues_sha256,
            prep.reused_existing,
            prep.capability,
            prep.source_index,
            source.id.clone(),
            source.name.clone(),
            source.regen_model.model_id.clone(),
            source.regen_model.model_label.clone(),
            samples.len(),
            prep.performance.rate(),
            prep.performance.notes().len(),
            spectral,
            voicing_ctrl,
        ))
    })
    .await;

    let (
        out_wav,
        effective_cues_path,
        sha,
        cues_sha,
        evidence_reused,
        cap,
        idx,
        source_id,
        source_name,
        model_id,
        model_label,
        sample_len,
        sample_rate,
        note_count,
        spectral,
        voicing_ctrl,
    ) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let head_gen = {
        let rec = guard
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Err(err) = rec.check_expected_head_generation(expected_head_generation) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        let rollback = rec.rollback_point();
        rec.sync_retained_pins(retained_run_ids);
        rec.record_cues_run_with_meta(
            run_id.clone(),
            out_wav.clone(),
            effective_cues_path.clone(),
            DryRevisionMeta {
                parent_run_id,
                stage1_base_run_id: Some(run_id.clone()),
                is_stage2_edit: false,
                source_index: Some(idx),
                label: Some(format!("Stage 1 Dry ({source_name})")),
            },
        );
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        rec.head_generation()
    };
    let wav_handle = guard.registry.register(&out_wav)?;
    let cues_handle = guard.registry.register(&effective_cues_path)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "drySha256": sha,
        "cuesSha256": cues_sha,
        "evidenceReused": evidence_reused,
        "analysisCapability": cap,
        "analyzerUsed": cap.analyzer_label(),
        "headGeneration": head_gen,
        "sourceIndex": idx,
        "sourceId": source_id,
        "sourceName": source_name,
        "regenModelId": model_id,
        "regenModelLabel": model_label,
        "samples": sample_len,
        "sampleRate": sample_rate,
        "noteCount": note_count,
        "spectral": spectral,
        "dryWavUrl": wav_handle,
        "cuesJsonUrl": cues_handle,
        "voicing": voicing_ctrl,
        "original_audio_opened": false,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `edit`, `sourceIndex`, CAS guards, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "camelCase")]
async fn dry_region_edit(
    session_id: String,
    edit: serde_json::Value,
    source_index: usize,
    voicing: Option<serde_json::Value>,
    cues_run_id: Option<String>,
    expected_current_dry_run_id: Option<String>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    commit: bool,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (dry_path, cues_path, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if commit {
            rec.check_expected_head_generation(expected_head_generation)?;
            rec.check_expected_active_dry(expected_current_dry_run_id.as_deref())?;
        }
        let (dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (dry, cues, rec.work_dir.clone())
    };

    let run_id = next_uid("reg");
    let run_dir = work_dir.join("region-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();
    let cues_path_bg = cues_path.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, cached_dry) =
            qa::read_audio(&dry_path).map_err(|e| TauriError::internal(e.to_string()))?;
        let perf: Performance = serde_json::from_reader(
            std::fs::File::open(&cues_path_bg).map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        perf.validate_source_free_packet().map_err(|e| {
            TauriError::invalid(format!("Cue packet failed source-free validation: {e}"))
        })?;
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let source = studio_catalog::get_validated_source(&sources, source_index)
            .map_err(TauriError::invalid)?;
        let voicing_ctrl: VoicingControls = match voicing {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid voicing payload: {e}")))?,
            _ => VoicingControls::default(),
        };
        let parsed_edit: DryRegionEdit =
            serde_json::from_value(edit).map_err(|e| TauriError::invalid(e.to_string()))?;

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Stage 2 region edit cancelled."));
        }
        let res = apply_dry_region_edit(&cached_dry, &perf, source, &voicing_ctrl, &parsed_edit)
            .map_err(|e| TauriError::invalid(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Stage 2 region edit cancelled."));
        }

        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_edited = run_dir_bg.join("edited-dry.wav");
        let out_before = run_dir_bg.join("before-slice.wav");
        let out_after = run_dir_bg.join("after-slice.wav");

        let edited_sha =
            write_wav_f32_atomic_with_hash(&out_edited, spec.sample_rate, &res.edited_dry)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let before_sha =
            write_wav_f32_atomic_with_hash(&out_before, spec.sample_rate, &res.before_slice)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let after_sha =
            write_wav_f32_atomic_with_hash(&out_after, spec.sample_rate, &res.after_slice)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let spectral = measure_spectral_summary(&res.edited_dry, spec.sample_rate);
        Ok((
            out_edited,
            out_before,
            out_after,
            edited_sha,
            before_sha,
            after_sha,
            res,
            spec.sample_rate,
            spectral,
        ))
    })
    .await;

    let (
        out_edited,
        out_before,
        out_after,
        edited_sha,
        before_sha,
        after_sha,
        res,
        sample_rate,
        spectral,
    ) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let head_gen = if commit {
        let rec = guard
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Err(err) = rec.check_expected_head_generation(expected_head_generation) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        if let Err(err) = rec.check_expected_active_dry(expected_current_dry_run_id.as_deref()) {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        let parent_id = RevisionLedger::normalize_run_id(cues_run_id.as_deref())
            .or_else(|| rec.active_dry_run_id())
            .map(str::to_string);
        let stage1_base = parent_id
            .as_deref()
            .and_then(|pid| rec.dry_run_meta(Some(pid)))
            .and_then(|m| m.stage1_base_run_id.clone())
            .or_else(|| parent_id.clone());
        let rollback = rec.rollback_point();
        rec.sync_retained_pins(retained_run_ids);
        rec.record_cues_run_with_meta(
            run_id.clone(),
            out_edited.clone(),
            cues_path,
            DryRevisionMeta {
                parent_run_id: parent_id,
                stage1_base_run_id: stage1_base,
                is_stage2_edit: true,
                source_index: Some(source_index),
                label: Some("Stage 2 Surgical Dry Edit".into()),
            },
        );
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
        Some(rec.head_generation())
    } else {
        guard.sessions.get(&session_id).map(|r| r.head_generation())
    };
    let edited_handle = guard.registry.register(&out_edited)?;
    let before_handle = guard.registry.register(&out_before)?;
    let after_handle = guard.registry.register(&out_after)?;

    Ok(serde_json::json!({
        "runId": run_id,
        "committed": commit,
        "headGeneration": head_gen,
        "editedWavUrl": edited_handle,
        "beforeSliceUrl": before_handle,
        "afterSliceUrl": after_handle,
        "edited_sha256": edited_sha,
        "before_slice_sha256": before_sha,
        "after_slice_sha256": after_sha,
        "start_sample": res.start_sample,
        "end_sample": res.end_sample,
        "crossfade_samples": res.crossfade_samples,
        "affected_notes": res.affected_notes,
        "effective_action": res.effective_action,
        "unresolved_note": res.unresolved_note,
        "outside_bit_identical": res.outside_bit_identical,
        "original_audio_opened": false,
        "sample_rate": sample_rate,
        "samples": res.edited_dry.len(),
        "spectral": spectral,
    }))
}

// Flat parameter list is required by `#[tauri::command(rename_all = "camelCase")]` to preserve
// existing JSON IPC wire compatibility (`sessionId`, `micEnabled`, `roomEnabled`, `rigConfig`, etc.) plus injected `State`.
#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "camelCase")]
async fn pipeline_render(
    session_id: String,
    mic_enabled: bool,
    room_enabled: bool,
    rig_config: serde_json::Value,
    plugin_slot: Option<serde_json::Value>,
    cues_run_id: Option<String>,
    preamp_drive: Option<f64>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let safe_drive = match preamp_drive {
        Some(v) if !v.is_finite() => {
            return Err(TauriError::invalid("preamp_drive must be a finite number."));
        }
        Some(v) => v.clamp(0.0, 1.0),
        None => 0.0,
    };

    let (dry_path, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, _cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (dry, rec.work_dir.clone())
    };

    let run_id = next_uid("pipe");
    let run_dir = work_dir.join("pipeline-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, cached_dry) =
            qa::read_audio(&dry_path).map_err(|e| TauriError::internal(e.to_string()))?;
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = studio_catalog::mic_catalog();
        let surfaces = studio_catalog::surface_catalog();
        let rig = parse_studio_rig_config(&rig_config, &sources, &mics, &surfaces)?;
        let parsed_slot: PluginSlotConfig = match plugin_slot {
            Some(v) if !v.is_null() => serde_json::from_value(v)
                .map_err(|e| TauriError::invalid(format!("Invalid pluginSlot payload: {e}")))?,
            _ => PluginSlotConfig::default(),
        };

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Pipeline render cancelled."));
        }
        let pipe_cfg = PostDryPipelineConfig {
            mic_enabled,
            room_enabled,
            rig: rig.clone(),
            plugin_slot: parsed_slot,
            preamp_drive: safe_drive,
        };
        let out_res = run_post_dry_pipeline(
            &cached_dry,
            spec.sample_rate,
            &pipe_cfg,
            &sources,
            &mics,
            &surfaces,
        );
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Pipeline render cancelled."));
        }

        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_wav = run_dir_bg.join("pipeline.wav");
        let wav_sha = write_wav_f32_atomic_with_hash(&out_wav, spec.sample_rate, &out_res.samples)
            .map_err(|e| TauriError::internal(e.to_string()))?
            .sha256;
        let spectral = measure_spectral_summary(&out_res.samples, spec.sample_rate);
        let acoustic_analysis = acoustic_math::analyze_studio_rig(&rig, &sources, &mics, &surfaces);
        Ok((
            out_wav,
            wav_sha,
            out_res.samples.len(),
            spec.sample_rate,
            out_res.summary,
            spectral,
            acoustic_analysis,
        ))
    })
    .await;

    let (out_wav, wav_sha, sample_len, sample_rate, summary, spectral, acoustic_analysis) =
        match bg_res {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&run_dir);
                return Err(e);
            }
        };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let wav_handle = guard.registry.register(&out_wav)?;
    if let Some(rec) = guard.sessions.get_mut(&session_id) {
        let rollback = rec.rollback_point();
        rec.record_pipeline_run(run_id.clone(), cues_run_id.as_deref(), out_wav);
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(err.into());
        }
    }

    Ok(serde_json::json!({
        "runId": run_id,
        "wavUrl": wav_handle,
        "wav_sha256": wav_sha,
        "samples": sample_len,
        "sample_rate": sample_rate,
        "summary": summary,
        "spectral": spectral,
        "acoustic_analysis": acoustic_analysis,
    }))
}

#[tauri::command(rename_all = "camelCase")]
async fn repair_gap(
    session_id: String,
    start_s: f64,
    gap_ms: f64,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !start_s.is_finite() || !gap_ms.is_finite() {
        return Err(TauriError::invalid(
            "start_s and gap_ms must be finite numbers.",
        ));
    }
    let (source_wav, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        (rec.source_wav.clone(), rec.work_dir.clone())
    };
    let run_id = next_uid("gap");
    let run_dir = work_dir.join("gap-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    enum GapOutcome {
        Filled {
            out_wav: PathBuf,
            start_frame: usize,
            end_frame: usize,
            rate: u32,
            source_sha: String,
            repaired_sha: String,
        },
        Declined {
            start_frame: usize,
            end_frame: usize,
            rate: u32,
            source_sha: String,
            message: String,
        },
    }

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, samples) =
            qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let rate = spec.sample_rate;
        let start_frame = ((start_s.max(0.0) * rate as f64).round() as usize).min(samples.len());
        let gap_frames = (gap_ms.clamp(0.25, 4.0) * 0.001 * rate as f64).round() as usize;
        let end_frame = start_frame.saturating_add(gap_frames).min(samples.len());

        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Gap repair cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_wav = run_dir_bg.join("repaired.wav");
        let source_sha = sha256_file(&source_wav)?;
        match gap::repair_wav(&source_wav, &out_wav, start_frame, end_frame) {
            Ok(_) => {
                if is_job_cancelled(&cancel) {
                    return Err(TauriError::cancelled("Gap repair cancelled."));
                }
                let repaired_sha = sha256_file(&out_wav)?;
                Ok(GapOutcome::Filled {
                    out_wav,
                    start_frame,
                    end_frame,
                    rate,
                    source_sha,
                    repaired_sha,
                })
            }
            Err(err) => Ok(GapOutcome::Declined {
                start_frame,
                end_frame,
                rate,
                source_sha,
                message: sanitize_tauri_error(err),
            }),
        }
    })
    .await;

    let outcome = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(e);
        }
    };

    match outcome {
        GapOutcome::Filled {
            out_wav,
            start_frame,
            end_frame,
            rate,
            source_sha,
            repaired_sha,
        } => {
            let mut guard = state
                .0
                .lock()
                .map_err(|_| TauriError::internal("State lock poisoned"))?;
            let wav_handle = guard.registry.register(&out_wav)?;
            Ok(serde_json::json!({
                "runId": run_id,
                "status": "filled",
                "startS": start_s.max(0.0),
                "gapMs": gap_ms.clamp(0.25, 4.0),
                "startFrame": start_frame,
                "endFrame": end_frame,
                "repairedFrames": end_frame.saturating_sub(start_frame),
                "sampleRate": rate,
                "sourceSha256": source_sha,
                "repairedSha256": repaired_sha,
                "repairedWavUrl": wav_handle,
                "unaffectedPreserved": true,
                "message": "Repaired explicit loss interval locally; outside samples preserved bit-identically.",
            }))
        }
        GapOutcome::Declined {
            start_frame,
            end_frame,
            rate,
            source_sha,
            message,
        } => {
            let _ = std::fs::remove_dir_all(&run_dir);
            Ok(serde_json::json!({
                "runId": run_id,
                "status": "declined",
                "startS": start_s.max(0.0),
                "gapMs": gap_ms.clamp(0.25, 4.0),
                "startFrame": start_frame,
                "endFrame": end_frame,
                "repairedFrames": 0,
                "sampleRate": rate,
                "sourceSha256": source_sha,
                "repairedSha256": serde_json::Value::Null,
                "repairedWavUrl": serde_json::Value::Null,
                "unaffectedPreserved": true,
                "message": message,
            }))
        }
    }
}

#[tauri::command(rename_all = "camelCase")]
async fn render_variants(
    session_id: String,
    selection: String,
    cues_run_id: Option<String>,
    dry_approved: bool,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !dry_approved {
        return Err(TauriError::invalid(
            "Stage 4 variants require passing the 5/5 human dry listening check first.",
        ));
    }
    let (source_wav, cues_path, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (_dry, cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (rec.source_wav.clone(), cues, rec.work_dir.clone())
    };
    let out_dir = work_dir.join("variants").join(next_uid("var"));
    let out_dir_bg = out_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Variant render cancelled."));
        }
        let manifest = qa::export_guitar_variants(
            &source_wav,
            &cues_path,
            &out_dir_bg,
            &selection,
            DryReviewStatus::ApprovedByHuman,
        )
        .map_err(|e| TauriError::invalid(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Variant render cancelled."));
        }
        Ok(manifest)
    })
    .await;

    let mut manifest = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&out_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    if let Some(exports) = manifest.get_mut("exports").and_then(|v| v.as_array_mut()) {
        for item in exports {
            if let Some(file_rel) = item.get("file").and_then(|v| v.as_str()).map(str::to_owned) {
                let candidate = out_dir.join(&file_rel);
                if let Ok(handle) = guard.registry.register(&candidate) {
                    if let Some(obj) = item.as_object_mut() {
                        obj.insert("url".into(), serde_json::Value::String(handle));
                    }
                }
            }
        }
    }
    Ok(manifest)
}

#[tauri::command(rename_all = "camelCase")]
async fn generate_technical_report(
    session_id: String,
    cues_run_id: String,
    pipeline_run_id: String,
    title: String,
    pipeline_label: String,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let (source_wav, after_wav, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, _cues) = rec.resolve_cues_run(Some(&cues_run_id))?;
        let pipe_opt =
            rec.resolve_pipeline_run_for_dry(Some(&pipeline_run_id), Some(&cues_run_id))?;
        (
            rec.source_wav.clone(),
            pipe_opt.unwrap_or(dry),
            rec.work_dir.clone(),
        )
    };

    let report_id = next_uid("rep");
    let report_dir = work_dir.join("reports").join(&report_id);
    let report_dir_bg = report_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (sb, before) =
            qa::read_audio(&source_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let (sa, after) =
            qa::read_audio(&after_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if sb.sample_rate != sa.sample_rate {
            return Err(TauriError::invalid(
                "Sample rate mismatch between before and after WAVs.",
            ));
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled(
                "Technical report generation cancelled.",
            ));
        }
        let report = technical_report::build_technical_report(
            &before,
            &after,
            sb.sample_rate,
            &sanitize_ipc_title(&title),
            &sanitize_ipc_title(&pipeline_label),
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled(
                "Technical report generation cancelled.",
            ));
        }

        ensure_private_dir(&report_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let report_json = report_dir_bg.join("report.json");
        let bytes =
            serde_json::to_vec_pretty(&report).map_err(|e| TauriError::internal(e.to_string()))?;
        report_export::atomic_write_bytes(&report_json, &bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((report, report_json))
    })
    .await;

    let (report, report_json) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&report_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    if let Some(rec) = guard.sessions.get_mut(&session_id) {
        let rollback = rec.rollback_point();
        rec.record_report_run(report_id.clone(), report_json);
        if let Err(err) = rec.persist_manifest() {
            rec.restore_rollback_point(rollback);
            let _ = std::fs::remove_dir_all(&report_dir);
            return Err(err.into());
        }
    }

    Ok(serde_json::json!({
        "reportId": report_id,
        "report": report,
    }))
}

#[tauri::command(rename_all = "camelCase")]
async fn export_technical_report(
    session_id: String,
    report_id: String,
    format: String,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let fmt = format.trim().to_ascii_lowercase();
    let ext = match fmt.as_str() {
        "pdf" => "pdf",
        "markdown" | "md" => "md",
        "docx" => "docx",
        _ => {
            return Err(TauriError::invalid(
                "Unsupported report format (expected pdf, markdown, or docx).",
            ))
        }
    };

    let cache_key = format!("{report_id}:{ext}");
    let report_json = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        if let Some((existing_handle, existing_filename, existing_receipt)) =
            rec.report_exports.get(&cache_key)
        {
            if guard.registry.resolve(existing_handle).is_ok() {
                return Ok(serde_json::json!({
                    "url": existing_handle,
                    "downloadUrl": existing_handle,
                    "filename": existing_filename,
                    "receipt": existing_receipt,
                    "format": ext,
                    "cached": true,
                }));
            }
        }
        rec.report_run_path(&report_id)
            .cloned()
            .ok_or_else(|| TauriError::not_found("Requested technical report was not found."))?
    };

    let filename = format!("technical-report.{ext}");
    let out_path = report_json
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(&filename);
    let out_path_bg = out_path.clone();

    let receipt = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let report: technical_report::TechnicalReport = serde_json::from_reader(
            std::fs::File::open(&report_json).map_err(|e| TauriError::internal(e.to_string()))?,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Report export cancelled."));
        }
        let receipt = report_export::export_report(&report, &out_path_bg, &fmt)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            let _ = std::fs::remove_file(&out_path_bg);
            return Err(TauriError::cancelled("Report export cancelled."));
        }
        Ok(receipt)
    })
    .await?;

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let handle = guard.registry.register(&out_path)?;
    if let Some(rec) = guard.sessions.get_mut(&session_id) {
        rec.report_exports.insert(
            cache_key,
            (handle.clone(), filename.clone(), receipt.clone()),
        );
    }

    Ok(serde_json::json!({
        "url": handle,
        "downloadUrl": handle,
        "filename": filename,
        "receipt": receipt,
        "format": ext,
        "cached": false,
    }))
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "camelCase")]
async fn export_daw_interchange(
    session_id: String,
    target: String,
    bit_depth: String,
    cues_run_id: String,
    pipeline_run_id: String,
    include_vector_stems: Option<bool>,
    include_removed_air: Option<bool>,
    book_prior_id: Option<String>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let editor_target = EditorTarget::from_id(&target).ok_or_else(|| {
        TauriError::invalid("Unsupported DAW target (expected audition, logic, daw, or soundcraft)")
    })?;
    let depth = ExportBitDepth::from_id(&bit_depth)
        .ok_or_else(|| TauriError::invalid("Unsupported bit depth (expected 24 or 32)"))?;
    let want_vector_stems = include_vector_stems.unwrap_or(false);
    let want_removed_air = include_removed_air.unwrap_or(false);
    let prior_idx = match book_prior_id.as_deref() {
        Some(raw) if !raw.trim().is_empty() => CATALOG_204
            .iter()
            .position(|p| p.id == raw.trim())
            .ok_or_else(|| TauriError::invalid("Unknown bookPriorId in CATALOG_204"))?,
        _ => 0,
    };

    let (source_wav, dry_wav, final_wav, cues_path, title, out_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, cues) = rec.resolve_cues_run(Some(&cues_run_id))?;
        let pipe_opt =
            rec.resolve_pipeline_run_for_dry(Some(&pipeline_run_id), Some(&cues_run_id))?;
        let out_dir = rec.work_dir.join("daw-interchange").join(format!(
            "{}-{}",
            editor_target.id(),
            next_uid("daw")
        ));
        (
            rec.source_wav.clone(),
            dry.clone(),
            pipe_opt.unwrap_or(dry),
            cues,
            rec.label.clone(),
            out_dir,
        )
    };
    let out_dir_bg = out_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (dry_spec, dry_samples) =
            qa::read_audio(&dry_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let (final_spec, final_samples) =
            qa::read_audio(&final_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if dry_spec.channels != 1 || final_spec.channels != 1 {
            return Err(TauriError::invalid(
                "Expected mono WAV stems for DAW interchange export",
            ));
        }
        if dry_spec.sample_rate != final_spec.sample_rate {
            return Err(TauriError::invalid(
                "Sample rate mismatch between dry and final stems",
            ));
        }
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("DAW interchange export cancelled."));
        }

        let markers = std::fs::File::open(&cues_path)
            .ok()
            .and_then(|f| serde_json::from_reader::<_, Performance>(f).ok())
            .filter(|perf| perf.validate_source_free_packet().is_ok())
            .map(|perf| markers_from_performance(&perf))
            .unwrap_or_default();

        let cached_vector_opt = if want_vector_stems {
            let controls = HdrSolidGradingControls {
                max_waves_per_slice: 32,
                ..Default::default()
            };
            Some(AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                &dry_samples,
                dry_spec.sample_rate,
                &CATALOG_204[prior_idx],
                &[],
                &controls,
            ))
        } else {
            None
        };

        let mut stems = vec![
            StemTrack {
                name: "Dry Take (Stage 1)",
                slug: "dry-take",
                samples: &dry_samples,
            },
            StemTrack {
                name: "Final Take (Stages 3-5)",
                slug: "final-take",
                samples: &final_samples,
            },
        ];
        if let Some(ref cached) = cached_vector_opt {
            stems.extend(vector_stem_tracks_from_cached(cached, want_removed_air));
        }

        // Audit M10: Never fabricate a default AudioPipelineEngine snapshot when no live snapshot exists.
        // Audit H02: Protect original source recording during staged DAW bundle export.
        let clean_title = sanitize_ipc_title(&title);
        let req = InterchangeExportRequest {
            session_title: &clean_title,
            sample_rate: dry_spec.sample_rate,
            bit_depth: depth,
            target: editor_target,
            stems: &stems,
            markers: &markers,
            engine_state: None,
            source_signature_note: Some(
                "Engine state snapshot was not supplied for this export; no default engine state was fabricated.",
            ),
        };
        let receipt = export_for_editor_protected(&out_dir_bg, &req, Some(source_wav.as_path()))
            .map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("DAW interchange export cancelled."));
        }
        Ok(receipt)
    })
    .await;

    let receipt = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&out_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let mut files = Vec::with_capacity(receipt.assets.len());
    for asset in &receipt.assets {
        let abs = out_dir.join(&asset.relative_path);
        let handle = guard.registry.register(&abs).ok();
        files.push(serde_json::json!({
            "role": asset.role,
            "relative_path": asset.relative_path,
            "sha256": asset.sha256,
            "bytes": asset.bytes,
            "downloadUrl": handle,
        }));
    }

    Ok(serde_json::json!({
        "target_id": receipt.target_id,
        "target_name": receipt.target_name,
        "sample_rate": receipt.sample_rate,
        "bit_depth": receipt.bit_depth,
        "stem_count": receipt.stem_count,
        "marker_count": receipt.marker_count,
        "original_audio_opened": receipt.original_audio_opened,
        "files": files,
    }))
}

#[tauri::command]
fn get_settings(state: State<'_, ManagedAppState>) -> SettingsSnapshot {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    spectracraft_mono::settings_store::load_settings(dir.as_deref())
}

#[tauri::command(rename_all = "camelCase")]
fn save_settings(
    settings: SpectraCraftSettings,
    state: State<'_, ManagedAppState>,
) -> Result<SettingsSnapshot, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    spectracraft_mono::settings_store::save_settings(dir.as_deref(), settings)
        .map_err(|e| TauriError::internal(e.to_string()))
}

#[tauri::command]
fn reset_settings(state: State<'_, ManagedAppState>) -> Result<SettingsSnapshot, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    spectracraft_mono::settings_store::reset_settings(dir.as_deref())
        .map_err(|e| TauriError::internal(e.to_string()))
}

#[tauri::command(rename_all = "camelCase")]
fn check_updates(
    online: bool,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let report = update_manager::run_update_check(&root, dir.as_deref(), online);
    serde_json::to_value(report).map_err(|e| TauriError::internal(e.to_string()))
}

#[tauri::command(rename_all = "camelCase")]
fn run_update_action(
    action: String,
    notice_id: String,
    target: String,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let dir = state.0.lock().ok().and_then(|g| g.app_data_dir.clone());
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let tgt = target.trim();
    let tgt_opt = if tgt.is_empty() { None } else { Some(tgt) };
    let res = match action.trim() {
        "not_now" => update_manager::apply_not_now(dir.as_deref(), &notice_id),
        "download_later" | "update_now" if cfg!(any(target_os = "ios", target_os = "android")) => {
            return Err(TauriError::invalid(
                "In-app source updates are disabled on iOS and Android; update SpectraCraft through your device app store or sideloaded release package.",
            ));
        }
        "download_later" => update_manager::apply_download_later(&root, dir.as_deref(), tgt_opt),
        "update_now" => update_manager::apply_update_now(&root, dir.as_deref(), tgt_opt),
        other => {
            return Err(TauriError::invalid(format!(
                "Unsupported update action '{other}'"
            )));
        }
    }
    .map_err(|e| TauriError::internal(e.to_string()))?;
    serde_json::to_value(res).map_err(|e| TauriError::internal(e.to_string()))
}

#[tauri::command(rename_all = "camelCase")]
fn read_scoped_media(
    handle: String,
    state: State<'_, ManagedAppState>,
) -> Result<Vec<u8>, TauriError> {
    let path = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.registry.resolve(&handle)?
    };
    let meta = std::fs::metadata(&path)
        .map_err(|_| TauriError::not_found("Unable to inspect scoped media artifact."))?;
    if meta.len() > MAX_SCOPED_READ_BYTES {
        return Err(TauriError::invalid(
            "Scoped media artifact exceeds maximum allowed IPC read size (256 MiB).",
        ));
    }
    std::fs::read(&path).map_err(|_| TauriError::not_found("Unable to read scoped media artifact."))
}

#[tauri::command(rename_all = "camelCase")]
fn get_help_doc(doc_id: String) -> Result<serde_json::Value, TauriError> {
    let (title, rel_path) = match doc_id.trim() {
        "help" | "user-guide" => ("SpectraCraft User Guide & Studio Reference", "docs/HELP.md"),
        "about" => ("About SpectraCraft", "docs/ABOUT.md"),
        "spec" | "math-spec" => ("SpectraCraft Math Spec (Laws 1–49)", "docs/MATH_SPEC.md"),
        "whitepaper" => ("SpectraCraft White Paper (Laws 1–49)", "WHITEPAPER.md"),
        "bible" | "agents" => ("SpectraCraft Governance & Rules", ".agents/AGENTS.md"),
        "state" => ("SpectraCraft Verification State", "STATE.json"),
        "readme" => ("SpectraCraft README", "README.md"),
        "craft-libs" => ("craft-libs Maintenance", "CRAFT_LIBS_MAINTENANCE.md"),
        "design-contract" => (
            "SpectraCraft Design Contract",
            "spectracraft-mono/DESIGN-CONTRACT.md",
        ),
        "platform" => ("Cross-Platform & Mobile Guide", "PLATFORM.md"),
        "plugin" => ("Post-Capture Plugin Guide", "PLUGIN_ARCHITECTURE.md"),
        "audio-integration" => (
            "SpectraCraft Native Audio & Workspace Map",
            "docs/CARBON_WORKSPACE_MAP.md",
        ),
        _ => return Err(TauriError::not_found("Unknown help document ID.")),
    };
    let candidate = Path::new(rel_path);
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(TauriError::invalid("Invalid document path."));
    }
    let content = std::env::current_dir()
        .ok()
        .and_then(|cwd| std::fs::canonicalize(&cwd).ok())
        .and_then(|root| {
            let full = std::fs::canonicalize(root.join(candidate)).ok()?;
            if full.starts_with(&root) && full.is_file() {
                std::fs::read_to_string(full).ok()
            } else {
                None
            }
        })
        .unwrap_or_else(|| {
            format!(
                "# {title}\n\nDocument `{rel_path}` is bundled with the SpectraCraft repository."
            )
        });
    Ok(serde_json::json!({
        "id": doc_id.trim(),
        "title": title,
        "path": rel_path,
        "content": content,
    }))
}

#[tauri::command(rename_all = "camelCase")]
fn activate_dry_revision(
    session_id: String,
    cues_run_id: Option<String>,
    expected_head_generation: Option<u64>,
    retained_run_ids: Option<Vec<String>>,
    pinned_run_ids: Option<Vec<String>>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let rec = guard
        .sessions
        .get_mut(&session_id)
        .ok_or_else(|| TauriError::not_found("Session not found"))?;
    let (dry_path, _cues_path) = rec.activate_dry_revision(
        cues_run_id.as_deref(),
        expected_head_generation,
        retained_run_ids.or(pinned_run_ids),
    )?;
    let dry_sha = sha256_file(&dry_path).ok();
    Ok(serde_json::json!({
        "ok": true,
        "activeDryRunId": rec.active_dry_run_id(),
        "drySha256": dry_sha,
        "headGeneration": rec.head_generation(),
    }))
}

#[tauri::command(rename_all = "camelCase")]
async fn restore_session(
    session_id: String,
    dry_run_id: Option<String>,
    stage1_base_run_id: Option<String>,
    activate: Option<bool>,
    expected_head_generation: Option<u64>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let should_activate = activate.unwrap_or(false);

    // Phase 1: Brief lock to resolve target revision paths without mutating state or doing disk I/O.
    let prepared = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec.prepare_restore(
            dry_run_id.as_deref(),
            stage1_base_run_id.as_deref(),
            should_activate,
            expected_head_generation,
        )?
    };

    // Phase 2: Validate WAV headers/samples, cue-sheet schema/source-free rules, and verification.json off-lock.
    let validated = tauri::async_runtime::spawn_blocking(move || prepared.validate_on_disk(true))
        .await
        .map_err(|e| {
            TauriError::internal(format!("Session restore validation worker failed: {e}"))
        })??;

    // Phase 3: Re-acquire lock, re-verify generation, commit & persist manifest with rollback on failure.
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let state_ref = &mut *guard;
    let restored = {
        let rec_mut = state_ref
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        rec_mut.commit_restore(&validated)?
    };

    let stage1_base_json =
        if let Some((base_id, base_dry_path, base_cues_path, base_dry_sha, base_cues_sha)) =
            validated.stage1_base_digests
        {
            let base_dry_handle = state_ref.registry.register(&base_dry_path)?;
            let base_cues_handle = state_ref.registry.register(&base_cues_path)?;
            Some(serde_json::json!({
                "runId": base_id,
                "dryWavUrl": base_dry_handle,
                "cuesJsonUrl": base_cues_handle,
                "drySha256": base_dry_sha,
                "cuesSha256": base_cues_sha,
            }))
        } else {
            None
        };

    let verification = validated
        .verification_json
        .unwrap_or_else(|| serde_json::json!({}));
    let cues = validated.cues_json_value;

    let rec_ro = state_ref
        .sessions
        .get(&session_id)
        .ok_or_else(|| TauriError::not_found("Session not found"))?;
    let mut payload = build_session_payload_for_revision(
        rec_ro,
        RevisionPayloadSpec {
            verification,
            cues,
            dry_wav_path: &restored.dry_wav,
            cues_json_path: &restored.cues_json,
            active_dry_run_id: restored.active_dry_run_id,
            stage1_base: stage1_base_json,
        },
        &mut state_ref.registry,
    )?;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("restored".into(), serde_json::json!(true));
    }
    Ok(payload)
}

#[tauri::command(rename_all = "camelCase")]
fn cancel_job(job_id: String, state: State<'_, ManagedAppState>) -> Result<bool, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let clean = job_id.trim();
    if clean.is_empty() {
        return Ok(false);
    }
    guard.record_cancelled_job(clean.to_string());
    Ok(true)
}

#[tauri::command(rename_all = "camelCase")]
async fn get_take_measurement(
    session_id: String,
    take: String,
    cues_run_id: Option<String>,
    pipeline_run_id: Option<String>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let target_wav = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        match take.trim().to_ascii_lowercase().as_str() {
            "original" => rec.source_wav.clone(),
            "dry" | "regenerated" => {
                let (dry_path, _cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
                dry_path
            }
            "capture" | "captured" => {
                let resolved = if cues_run_id.is_some() {
                    rec.resolve_pipeline_run_for_dry(
                        pipeline_run_id.as_deref(),
                        cues_run_id.as_deref(),
                    )?
                } else {
                    rec.resolve_pipeline_run(pipeline_run_id.as_deref())?
                };
                resolved.ok_or_else(|| {
                    TauriError::not_found("No rendered capture take available yet.")
                })?
            }
            other => {
                return Err(TauriError::invalid(format!(
                    "Unsupported take '{other}' (expected original, dry, or capture)."
                )));
            }
        }
    };

    run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Measurement cancelled."));
        }
        let (spec, samples) =
            qa::read_audio(&target_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        let sha = spectracraft_mono::app_session::sha256_f32_slice(&samples);
        let report = spectracraft_mono::metrics::compute_artifact_measurement(
            0,
            sha,
            &samples,
            spec.channels,
            spec.sample_rate,
        )
        .map_err(|e| TauriError::internal(e.to_string()))?;
        serde_json::to_value(&report).map_err(|e| TauriError::internal(e.to_string()))
    })
    .await
}

#[tauri::command]
fn get_book_priors_catalog() -> serde_json::Value {
    let items: Vec<serde_json::Value> = CATALOG_204
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            serde_json::json!({
                "index": idx,
                "id": p.id,
                "displayName": p.display_name,
                "family": format!("{:?}", p.family),
                "f0MinHz": p.f0_range_hz.0,
                "f0MaxHz": p.f0_range_hz.1,
            })
        })
        .collect();
    serde_json::json!({
        "count": items.len(),
        "priors": items,
    })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "camelCase")]
async fn render_vector_slider_mix(
    session_id: String,
    cues_run_id: Option<String>,
    fullness_and_depth: f64,
    pluck_clarity: f64,
    floor_cleanliness: f64,
    solo_stem: Option<String>,
    book_prior_id: Option<String>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if !fullness_and_depth.is_finite()
        || !pluck_clarity.is_finite()
        || !floor_cleanliness.is_finite()
    {
        return Err(TauriError::invalid(
            "Vector slider parameters must be finite numbers in [0.0, 1.0].",
        ));
    }
    let pro_solo = match solo_stem
        .as_deref()
        .unwrap_or("full_mix")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "full_mix" | "full" | "" => SoloVectorStem::FullMix,
        "pluck_detail" | "pluck" => SoloVectorStem::PluckDetail,
        "dry_strings" | "strings" => SoloVectorStem::DryStrings,
        "wooden_body" | "wood" => SoloVectorStem::WoodenBody,
        "stage_depth" | "stage" => SoloVectorStem::StageDepth,
        "removed_air" | "trash" => SoloVectorStem::RemovedAir,
        _ => {
            return Err(TauriError::invalid(
                "Unsupported soloStem (expected full_mix, pluck_detail, dry_strings, wooden_body, stage_depth, or removed_air).",
            ));
        }
    };
    let prior_idx = match book_prior_id.as_deref() {
        Some(raw) if !raw.trim().is_empty() => CATALOG_204
            .iter()
            .position(|p| p.id == raw.trim())
            .ok_or_else(|| TauriError::invalid("Unknown bookPriorId in CATALOG_204"))?,
        _ => 0,
    };
    let sliders = RealtimeSliderParams {
        fullness_and_depth_0_to_1: fullness_and_depth.clamp(0.0, 1.0),
        pluck_clarity_0_to_1: pluck_clarity.clamp(0.0, 1.0),
        floor_cleanliness_0_to_1: floor_cleanliness.clamp(0.0, 1.0),
        solo_removed_air: pro_solo == SoloVectorStem::RemovedAir,
        pro_solo_stem: pro_solo,
    };

    let (dry_wav, work_dir) = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (dry, _cues) = rec.resolve_cues_run(cues_run_id.as_deref())?;
        (dry, rec.work_dir.clone())
    };

    let run_id = next_uid("vmix");
    let run_dir = work_dir.join("vector-slider-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        let (spec, dry_samples) =
            qa::read_audio(&dry_wav).map_err(|e| TauriError::internal(e.to_string()))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Vector slider mix cancelled."));
        }
        let controls = HdrSolidGradingControls {
            max_waves_per_slice: 32,
            ..Default::default()
        };
        let prior = &CATALOG_204[prior_idx];
        let stems = AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
            &dry_samples,
            spec.sample_rate,
            prior,
            &[],
            &controls,
        );
        let mixed = AcousticHdrSolidPipeline::mix_realtime_from_stems(&stems, &sliders);
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Vector slider mix cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let out_wav = run_dir_bg.join("vector-mix.wav");
        let wav_info = write_wav_f32_atomic_with_hash(&out_wav, spec.sample_rate, &mixed)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        Ok((
            out_wav,
            wav_info.sha256,
            spec.sample_rate,
            mixed.len(),
            stems.telemetry,
            prior.id,
        ))
    })
    .await;

    let (out_wav, sha256, sample_rate, frames, telemetry, prior_id) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let wav_handle = guard.registry.register(&out_wav)?;
    Ok(serde_json::json!({
        "runId": run_id,
        "bookPriorId": prior_id,
        "sampleRate": sample_rate,
        "frames": frames,
        "sha256": sha256,
        "wavUrl": wav_handle,
        "sliders": sliders,
        "telemetry": telemetry,
    }))
}

fn build_default_tauri_canvas_layers(cues_path: &Path) -> (Vec<vc_codec::VectorCanvasLayer>, u64) {
    let mut sr = 48_000_u32;
    let mut dur_s = 1.0_f64;
    let mut base_hz = 220.0_f64;
    if let Ok(file) = std::fs::File::open(cues_path) {
        if let Ok(perf) = serde_json::from_reader::<_, Performance>(file) {
            sr = perf.rate().clamp(8_000, 384_000);
            dur_s = (perf.samples() as f64 / f64::from(sr)).clamp(0.25, 600.0);
            if let Some(first_note) = perf.notes().first() {
                if let Some(&hz0) = first_note.hz.first() {
                    if hz0.is_finite() && hz0 > 20.0 {
                        base_hz = hz0;
                    }
                }
            }
        }
    }
    let dur_ticks = ((dur_s * (vc_codec::MASTER_TICKS_PER_SEC as f64)).round() as u64)
        .max(vc_codec::MASTER_TICKS_PER_SEC / 4);
    let c0 = vc_codec::hz_to_cents(base_hz);
    let spine = vc_codec::SteffenSpline::from_points(&[
        (0, c0 as f32),
        (dur_ticks / 2, (c0 + 4.0) as f32),
        (dur_ticks, (c0 - 2.0) as f32),
    ]);
    let pan = vc_codec::SteffenSpline::constant(dur_ticks, 0.0);
    let make_layer = |layer_id: u32, amp_scale: f32, eq_db: f64| vc_codec::VectorCanvasLayer {
        layer_id,
        role_folder: 1,
        optional_brush_hint: Some(1),
        live_filters: vec![vc_codec::BiquadTransfer::peaking_eq(
            f64::from(sr),
            base_hz * 2.0,
            1.2,
            eq_db,
        )],
        live_filter_ref_sr: sr,
        tonal_tubes: vec![vc_codec::TonalTubePrimitive {
            spine_id: 101,
            start_tick: 0,
            end_tick: dur_ticks,
            pan_azimuth: pan.clone(),
            spine_cents: spine.clone(),
            partials: (1..=6_usize)
                .map(|h| vc_codec::PartialStroke {
                    freq_ratio: h as f32,
                    initial_phase_rad: 0.15 * (h as f32),
                    amp_lin: vc_codec::SteffenSpline::from_points(&[
                        (0, amp_scale / (h as f32)),
                        (dur_ticks, (amp_scale * 0.35) / (h as f32)),
                    ]),
                })
                .collect(),
        }],
        resonators: vec![vc_codec::ResonatorStroke {
            start_tick: 0,
            end_tick: dur_ticks,
            center_hz: (base_hz * 0.9).clamp(80.0, 2400.0) as f32,
            q_factor: 5.5,
            noise_stream_tag: 0x5C20_0000_u64 + u64::from(layer_id),
            amp_lin: vc_codec::SteffenSpline::constant(dur_ticks, 0.0015 * amp_scale),
        }],
        transients: vec![vc_codec::TransientStrokeAtom {
            start_tick: dur_ticks / 16,
            duration_ticks: (vc_codec::MASTER_TICKS_PER_SEC / 250).max(1),
            center_hz: (base_hz * 4.0).clamp(400.0, 8000.0) as f32,
            bandwidth_q: 2.2,
            peak_amp: 0.03 * amp_scale,
            pan_azimuth: 0.0,
        }],
    };
    (
        vec![make_layer(1, 0.18, 2.5), make_layer(2, 0.09, -1.5)],
        dur_ticks,
    )
}

fn read_source_wav_into_universal(source_wav: &Path) -> Result<UniversalWav, TauriError> {
    let mut wav = read_universal_wav(source_wav, None).map_err(TauriError::invalid)?;
    if wav.ch_data.first().is_none_or(Vec::is_empty) {
        return Err(TauriError::invalid(
            "Source WAV contains zero audio frames.",
        ));
    }
    if wav.ch_data.len() == 1 {
        let mono = wav.ch_data[0].clone();
        wav.ch_data.push(mono);
        wav.channels = 2;
    }
    Ok(wav)
}

#[tauri::command(rename_all = "camelCase")]
async fn mount_external_library(
    file_name: String,
    library_bytes: Vec<u8>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    if library_bytes.is_empty() || library_bytes.len() > MAX_UPLOAD_WAV_BYTES {
        return Err(TauriError::invalid(
            "External library payload must be between 1 byte and 64 MiB.",
        ));
    }
    let safe_name = sanitize_display_filename(&file_name);
    let lower = safe_name.to_ascii_lowercase();
    if lower.ends_with(".dsproduct") {
        return Err(TauriError::invalid(
            "DRM-encrypted .dsproduct archives are refused by clean-room policy; mount open .sclib, .dslibrary, .dspreset, .sfz, or .nki libraries.",
        ));
    }
    let workspace_root = {
        let guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        guard.registry.workspace_root().to_path_buf()
    };
    let mount_id = next_uid("lib");
    let mount_dir = workspace_root.join("mounted-libs").join(&mount_id);
    ensure_private_dir(&mount_dir).map_err(|e| TauriError::internal(e.to_string()))?;
    let staged_path = mount_dir.join(&safe_name);
    write_private_file(&staged_path, &library_bytes, true)
        .map_err(|e| TauriError::internal(e.to_string()))?;

    let is_zip = lower.ends_with(".dslibrary")
        || lower.ends_with(".sclib")
        || (library_bytes.len() >= 4 && &library_bytes[0..4] == b"PK\x03\x04");
    if is_zip {
        let fd_before = vc_codec::count_open_file_descriptors();
        let zones = match vc_codec::mount_pkzip_dslibrary_zero_handle(&staged_path) {
            Ok(z) => z,
            Err(vc_codec::DsPreflightError::EncryptedDsProductUnsupported(msg)) => {
                let _ = std::fs::remove_dir_all(&mount_dir);
                return Err(TauriError::invalid(format!(
                    "Refused DRM-encrypted archive: {msg}"
                )));
            }
            Err(other) => {
                let _ = std::fs::remove_dir_all(&mount_dir);
                return Err(TauriError::invalid(format!(
                    "Zero-handle archive mount failed: {other:?}"
                )));
            }
        };
        let fd_after = vc_codec::count_open_file_descriptors();
        let retained_fds = fd_after.saturating_sub(fd_before);
        let zone_summaries: Vec<serde_json::Value> = zones
            .iter()
            .map(|z| {
                serde_json::json!({
                    "zoneId": z.zone_id,
                    "label": z.label,
                    "midiRoot": z.midi_root,
                    "loNote": z.midi_root,
                    "hiNote": z.midi_root,
                    "loVel": z.vel_lo,
                    "hiVel": z.vel_hi,
                    "sampleRate": z.sample_rate,
                    "channels": z.channels,
                    "bitsPerSample": z.bits_per_sample,
                    "totalFrames": z.total_frames,
                })
            })
            .collect();
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let handle = guard.registry.register(&staged_path)?;
        Ok(serde_json::json!({
            "mountId": mount_id,
            "fileName": safe_name,
            "mountKind": "zero_handle_pkzip",
            "zoneCount": zone_summaries.len(),
            "retainedOpenFds": retained_fds,
            "libraryUrl": handle,
            "zones": zone_summaries,
        }))
    } else {
        let cat = match vc_codec::dispatch_clean_room_sampler_import(
            &safe_name,
            &library_bytes,
            &vc_codec::DsEngineVocabulary::default_embedded(),
        ) {
            Ok(cat) => cat,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&mount_dir);
                return Err(TauriError::invalid(e.to_string()));
            }
        };
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let handle = guard.registry.register(&staged_path)?;
        let summary = format!(
            "Imported {} clean-room zone(s) ({} healed path fix(es)).",
            cat.zones.len(),
            cat.healed_path_fixes.len()
        );
        Ok(serde_json::json!({
            "mountId": mount_id,
            "fileName": safe_name,
            "mountKind": cat.source_format,
            "zoneCount": cat.zones.len(),
            "retainedOpenFds": 0,
            "libraryUrl": handle,
            "summary": summary,
        }))
    }
}

#[tauri::command(rename_all = "camelCase")]
async fn rerecord_equal_depth_take(
    session_id: String,
    velocity_offset_blend: Option<f64>,
    target_peak_dbfs: Option<f64>,
    job_id: Option<String>,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let blend = velocity_offset_blend.unwrap_or(0.0);
    if !blend.is_finite() || !(0.0..=1.0).contains(&blend) {
        return Err(TauriError::invalid(
            "velocityOffsetBlend must be finite within [0.0, 1.0].",
        ));
    }
    let peak_dbfs = target_peak_dbfs.unwrap_or(-2.20);
    if !peak_dbfs.is_finite() || !(-24.0..=-0.1).contains(&peak_dbfs) {
        return Err(TauriError::invalid(
            "targetPeakDbfs must be finite within [-24.0, -0.1].",
        ));
    }

    let (source_wav, label, work_dir) = {
        let mut guard = state
            .0
            .lock()
            .map_err(|_| TauriError::internal("State lock poisoned"))?;
        let _ = guard.ensure_session_rehydrated(&session_id);
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        (
            rec.source_wav.clone(),
            rec.label.clone(),
            rec.work_dir.clone(),
        )
    };

    let run_id = next_uid("eqdepth");
    let run_dir = work_dir.join("equal-depth-runs").join(&run_id);
    let run_dir_bg = run_dir.clone();
    let source_wav_bg = source_wav.clone();

    let bg_res = run_blocking_cancellable(&state, job_id.as_deref(), move |cancel| {
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Equal-Depth re-record cancelled."));
        }
        let raw_wav = read_source_wav_into_universal(&source_wav_bg)?;
        let policy = IngestPolicy {
            label: label.clone(),
            prefer_zero_copy_mount: false,
            ..IngestPolicy::default()
        };
        let route = route_incoming_audio_asset(&raw_wav, policy);
        let cfg = EqualDepthConfig {
            label,
            ..EqualDepthConfig::default()
        };
        let eq_res = rerecord_to_equal_depth_studio_canvas(&raw_wav, cfg);
        let soft_res = rerecord_soft_track_to_24bit_headroom(&raw_wav, peak_dbfs, None);
        let archival_splice = stream_full_mix_archival_spliced_master(&raw_wav, false);
        let blended = apply_dynamic_velocity_blend(
            &eq_res.out_channels,
            eq_res.receipt.original_capture_gain_offset_db,
            blend,
        );
        let mono_take2 = blended
            .first()
            .cloned()
            .ok_or_else(|| TauriError::internal("Equal-Depth output contained zero channels."))?;
        if is_job_cancelled(&cancel) {
            return Err(TauriError::cancelled("Equal-Depth re-record cancelled."));
        }
        ensure_private_dir(&run_dir_bg).map_err(|e| TauriError::internal(e.to_string()))?;
        let take2_path = run_dir_bg.join("take2-equal-depth.wav");
        let take2_sha =
            write_wav_f32_atomic_with_hash(&take2_path, eq_res.sample_rate, &mono_take2)
                .map_err(|e| TauriError::internal(e.to_string()))?
                .sha256;
        let gap_frames = (eq_res.sample_rate as usize) / 4;
        let two_take_bytes =
            build_locked_two_take_ab_wav_24bit(&raw_wav, &eq_res, None, gap_frames);
        let two_take_path = run_dir_bg.join("locked-two-take-ab-24bit.wav");
        report_export::atomic_write_bytes(&two_take_path, &two_take_bytes)
            .map_err(|e| TauriError::internal(e.to_string()))?;
        let two_take_sha = digest::sha256(&two_take_bytes);
        Ok((
            take2_path,
            two_take_path,
            take2_sha,
            two_take_sha,
            route.mode.badge_label().to_owned(),
            eq_res.receipt,
            soft_res.diagnostics,
            archival_splice,
        ))
    })
    .await;

    let (
        take2_path,
        two_take_path,
        take2_sha,
        two_take_sha,
        route_badge,
        eq_receipt,
        soft_diag,
        archival_splice,
    ) = match bg_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&run_dir);
            return Err(e);
        }
    };

    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let take1_handle = guard.registry.register(&source_wav)?;
    let take2_handle = guard.registry.register(&take2_path)?;
    let two_take_handle = guard.registry.register(&two_take_path)?;
    let archival_summary = archival_splice.one_line_summary();
    let archival_bands_json: Vec<serde_json::Value> = archival_splice
        .bands
        .iter()
        .map(|b| {
            serde_json::json!({
                "label": b.label,
                "peakDbfs": b.peak_dbfs,
                "rmsDbfs": b.rms_dbfs,
                "crestDb": b.crest_db,
                "energySharePct": b.energy_share_pct,
                "subsonicExcursionRatio": b.subsonic_excursion_ratio,
            })
        })
        .collect();

    Ok(serde_json::json!({
        "runId": run_id,
        "ingestModeBadge": route_badge,
        "take1RawWavUrl": take1_handle,
        "take2EqualDepthWavUrl": take2_handle,
        "lockedTwoTakeAbWavUrl": two_take_handle,
        "take2Sha256": take2_sha,
        "lockedTwoTakeAbSha256": two_take_sha,
        "velocityOffsetBlend": blend,
        "equalDepthReceipt": {
            "containerBits": eq_receipt.container_bits,
            "detectedTrueBits": eq_receipt.detected_true_bits,
            "detectedQuantumLsb": eq_receipt.detected_quantum_lsb,
            "playableOnsetFrame": eq_receipt.playable_onset_frame,
            "onsetTrimMs": eq_receipt.onset_trim_ms,
            "rawLufsActive": eq_receipt.raw_lufs_active,
            "outLufsActive": eq_receipt.out_lufs_active,
            "peelStrengthPct": eq_receipt.peel_strength_pct,
            "floorAdvantageOverFaderDb": eq_receipt.floor_advantage_over_fader_db,
            "originalCaptureGainOffsetDb": eq_receipt.original_capture_gain_offset_db,
        },
        "softTrackDiagnostics": {
            "hissAdvantageOverFaderDb": soft_diag.hiss_advantage_over_fader_db,
            "rawEffectiveBits": soft_diag.raw_effective_bits,
            "effectiveOutputBits": 24.0_f64,
        },
        "transducerBandReceipt": {
            "summary": archival_summary,
            "sampleRate": archival_splice.sample_rate,
            "totalFrames": archival_splice.total_frames,
            "chunkFrames": archival_splice.chunk_frames,
            "chunksProcessed": archival_splice.chunks_processed,
            "nullResidualDbfs": archival_splice.null_residual_dbfs,
            "maxAbsReconstructionErr": archival_splice.max_abs_reconstruction_err,
            "dcOffsetLeft": archival_splice.dc_offset_left,
            "dcOffsetRight": archival_splice.dc_offset_right,
            "subsonicExcursionRatio": archival_splice.subsonic_excursion_ratio,
            "bands": archival_bands_json,
        },
    }))
}

#[tauri::command(rename_all = "camelCase")]
fn flatten_vector_layers(
    session_id: String,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    let (cues_path, work_dir) = {
        let rec = guard
            .sessions
            .get(&session_id)
            .ok_or_else(|| TauriError::not_found("Session not found"))?;
        let (_dry, cues) = rec.resolve_cues_run(None)?;
        (cues, rec.work_dir.clone())
    };
    let (source_layers, dur_ticks) = match guard.flatten_states.get(&session_id) {
        Some((layers, _)) if layers.len() >= 2 => (layers.clone(), vc_codec::MASTER_TICKS_PER_SEC),
        _ => build_default_tauri_canvas_layers(&cues_path),
    };
    let before_count = source_layers.len();
    let (compound, receipt) =
        vc_codec::flatten_layers_to_compound_vector(source_layers, 900, 1, dur_ticks, 18.0);
    let tube_count = compound.tonal_tubes.len();
    let compound_id = compound.layer_id;
    let scene = vc_codec::VectorCodecSceneV1 {
        duration_ticks: dur_ticks.max(1),
        preroll_ticks: ((vc_codec::MASTER_TICKS_PER_SEC / 20).max(1)) as u32,
        master_glue_gain_lin: vc_codec::SteffenSpline::constant(dur_ticks.max(1), 1.0),
        layers: vec![compound.clone()],
    };
    let vcs1_bytes = scene.to_vcs1_bytes();
    let scene_dir = work_dir.join("vector-scenes");
    ensure_private_dir(&scene_dir).map_err(|e| TauriError::internal(e.to_string()))?;
    let vcpack_path = scene_dir.join("flattened-compound.vcpack");
    report_export::atomic_write_bytes(&vcpack_path, &vcs1_bytes)
        .map_err(|e| TauriError::internal(e.to_string()))?;
    let vcpack_handle = guard.registry.register(&vcpack_path)?;
    guard
        .flatten_states
        .insert(session_id, (vec![compound], Some(receipt)));
    Ok(serde_json::json!({
        "beforeLayerCount": before_count,
        "afterLayerCount": 1,
        "compoundLayerId": compound_id,
        "tonalTubeCount": tube_count,
        "unflattenReady": true,
        "vcpackUrl": vcpack_handle,
        "vcpackByteLen": vcs1_bytes.len(),
    }))
}

#[tauri::command(rename_all = "camelCase")]
fn unflatten_vector_layers(
    session_id: String,
    state: State<'_, ManagedAppState>,
) -> Result<serde_json::Value, TauriError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| TauriError::internal("State lock poisoned"))?;
    let _ = guard.ensure_session_rehydrated(&session_id);
    if !guard.sessions.contains_key(&session_id) {
        return Err(TauriError::not_found("Session not found"));
    }
    let Some((layers_slot, receipt_slot)) = guard.flatten_states.get_mut(&session_id) else {
        return Err(TauriError::invalid(
            "No active compound vector flatten receipt exists for the requested session.",
        ));
    };
    let Some(receipt) = receipt_slot.take() else {
        return Err(TauriError::invalid(
            "Compound vector layers are already unflattened for the requested session.",
        ));
    };
    let restored = vc_codec::unflatten_compound_layer(receipt);
    let restored_count = restored.len();
    *layers_slot = restored;
    Ok(serde_json::json!({
        "restoredLayerCount": restored_count,
        "unflattenReady": false,
    }))
}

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
        eprintln!("error while running SpectraCraft Tauri shell: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
