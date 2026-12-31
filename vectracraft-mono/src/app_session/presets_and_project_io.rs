// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Session preset validation and atomic native project bundle I/O spoke.
use super::*;

/// Versioned settings/session JSON saved atomically through `report_export::atomic_write_bytes`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPresetFile {
    pub version: u32,
    pub kind: SaveKind,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub source_sha256: Option<String>,
    #[serde(default)]
    pub dry_sha256: Option<String>,
    #[serde(default)]
    pub approved_dry_sha256: Option<String>,
    pub selected_source_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book_prior_id: Option<String>,
    pub voicing: VoicingControls,
    pub mic_enabled: bool,
    #[serde(default)]
    pub preamp_drive: f64,
    pub room_enabled: bool,
    pub rig: StudioRig,
    pub plugin_slot: PluginSlotConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hdr_solid_grading: Option<crate::book_priors::HdrSolidGradingControls>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realtime_sliders: Option<crate::book_priors::RealtimeSliderParams>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vector_region_pins: Vec<VectorRegionPin>,
    pub selection: Option<[f64; 2]>,
    pub marquee_hz: Option<[f64; 2]>,
    pub region_edit_draft: DryRegionEdit,
    pub dry_checklist: DryReviewChecklist,
}

pub(super) fn sanitize_realtime_sliders(
    sliders: crate::book_priors::RealtimeSliderParams,
) -> crate::book_priors::RealtimeSliderParams {
    crate::book_priors::RealtimeSliderParams {
        fullness_and_depth_0_to_1: if sliders.fullness_and_depth_0_to_1.is_finite() {
            sliders.fullness_and_depth_0_to_1.clamp(0.0, 1.0)
        } else {
            0.35
        },
        pluck_clarity_0_to_1: if sliders.pluck_clarity_0_to_1.is_finite() {
            sliders.pluck_clarity_0_to_1.clamp(0.0, 1.0)
        } else {
            0.53
        },
        floor_cleanliness_0_to_1: if sliders.floor_cleanliness_0_to_1.is_finite() {
            sliders.floor_cleanliness_0_to_1.clamp(0.0, 1.0)
        } else {
            0.50
        },
        solo_removed_air: sliders.solo_removed_air,
        pro_solo_stem: sliders.pro_solo_stem,
    }
}

pub(super) fn validate_preset_sliders_and_pins(
    sliders_opt: Option<crate::book_priors::RealtimeSliderParams>,
    pins: &[VectorRegionPin],
) -> Result<
    (
        crate::book_priors::RealtimeSliderParams,
        Vec<VectorRegionPin>,
    ),
    String,
> {
    let sliders = match sliders_opt {
        Some(s) => {
            if !s.fullness_and_depth_0_to_1.is_finite()
                || !s.pluck_clarity_0_to_1.is_finite()
                || !s.floor_cleanliness_0_to_1.is_finite()
            {
                return Err("Preset realtime_sliders values must be finite".to_owned());
            }
            sanitize_realtime_sliders(s)
        }
        None => crate::book_priors::RealtimeSliderParams::default(),
    };
    if pins.len() > 256 {
        return Err("Preset vector_region_pins exceeds 256 pins".to_owned());
    }
    let mut seen_pin_ids = std::collections::HashSet::with_capacity(pins.len());
    let mut clean_pins = Vec::with_capacity(pins.len());
    for pin in pins {
        if pin.pin_id.trim().is_empty()
            || pin.pin_id.chars().count() > 64
            || pin.pin_id.chars().any(char::is_control)
        {
            return Err(
                "Vector region pin_id must be non-empty, <= 64 chars, and free of control characters"
                    .to_owned(),
            );
        }
        if !seen_pin_ids.insert(pin.pin_id.as_str()) {
            return Err(format!(
                "Duplicate vector region pin_id '{}' in preset",
                pin.pin_id
            ));
        }
        if !pin.start_s.is_finite()
            || !pin.end_s.is_finite()
            || pin.start_s < 0.0
            || pin.end_s <= pin.start_s
            || !pin.strength.is_finite()
        {
            return Err(
                "Vector region pin time bounds and strength must be finite and ordered".to_owned(),
            );
        }
        match (pin.min_hz, pin.max_hz) {
            (None, None) => {}
            (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo => {}
            _ => {
                return Err(
                    "Vector region pin min_hz/max_hz must both be absent or finite with max_hz > min_hz"
                        .to_owned(),
                );
            }
        }
        let mut p = pin.clone();
        p.pass_step = p.pass_step.clamp(1, 8);
        p.strength = p.strength.clamp(0.0, 1.0);
        clean_pins.push(p);
    }
    Ok((sliders, clean_pins))
}

pub(super) fn validate_preset_selection_and_region_draft(
    doc: &SessionPresetFile,
    context: &str,
) -> Result<(), String> {
    if let Some([a, b]) = doc.selection {
        if !a.is_finite() || !b.is_finite() || a < 0.0 || b < a {
            return Err(format!(
                "Invalid selection bounds in {context}: must be finite, non-negative, and ordered"
            ));
        }
    }
    if let Some([a, b]) = doc.marquee_hz {
        if !a.is_finite() || !b.is_finite() || a < 0.0 || b <= a {
            return Err(format!(
                "Invalid marquee frequency bounds in {context}: must be finite, non-negative, and strictly ordered"
            ));
        }
    }
    let draft = &doc.region_edit_draft;
    if draft.id.chars().count() > 64
        || draft.id.chars().any(char::is_control)
        || draft.kind.chars().count() > 32
        || draft.kind.chars().any(char::is_control)
        || draft.note.chars().count() > 512
        || draft.note.chars().any(char::is_control)
    {
        return Err(format!(
            "Invalid region edit draft text fields in {context}: length bounds exceeded or control characters present"
        ));
    }
    let hz_ok = match (draft.min_hz, draft.max_hz) {
        (None, None) => true,
        (Some(lo), Some(hi)) => lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo,
        (Some(lo), None) => lo.is_finite() && lo >= 0.0,
        (None, Some(hi)) => hi.is_finite() && hi > 0.0,
    };
    if !draft.start_s.is_finite()
        || !draft.end_s.is_finite()
        || draft.start_s < 0.0
        || draft.end_s < draft.start_s
        || !draft.strength.is_finite()
        || draft.strength < 0.0
        || !draft.crossfade_ms.is_finite()
        || draft.crossfade_ms < 0.0
        || !hz_ok
    {
        return Err(format!(
            "Invalid region edit draft parameters in {context}: must be finite, non-negative, and ordered"
        ));
    }
    Ok(())
}

pub(super) fn validate_preset_prior_and_hdr(
    book_prior_id: Option<&str>,
    hdr_solid_grading: Option<crate::book_priors::HdrSolidGradingControls>,
) -> Result<
    (
        Option<usize>,
        bool,
        crate::book_priors::HdrSolidGradingControls,
    ),
    String,
> {
    let prior_idx = match book_prior_id {
        Some(id) => {
            let Some(idx) = crate::book_priors::CATALOG_204
                .iter()
                .position(|p| p.id == id)
            else {
                return Err(format!("Unknown book_prior_id '{id}' in preset file"));
            };
            Some(idx)
        }
        None => None,
    };
    let (hdr_enabled, hdr_controls) = match hdr_solid_grading {
        Some(mut g) => {
            if !g.pluck_snap.is_finite()
                || !g.overtone_shimmer.is_finite()
                || !g.wooden_body_depth.is_finite()
                || !g.floor_depth.is_finite()
                || !g.midtone_fullness_zone.is_finite()
                || !g.damaged_cutoff_hz.is_finite()
            {
                return Err("Preset hdr_solid_grading parameters must be finite".to_owned());
            }
            if let Some([a, b]) = g.dropout_window_s {
                if !a.is_finite() || !b.is_finite() || a < 0.0 || b < a {
                    return Err(
                        "Preset hdr_solid_grading dropout_window_s must be finite and ordered"
                            .to_owned(),
                    );
                }
            }
            g.pluck_snap = g.pluck_snap.clamp(0.50, 1.80);
            g.overtone_shimmer = g.overtone_shimmer.clamp(0.00, 2.00);
            g.wooden_body_depth = g.wooden_body_depth.clamp(0.00, 1.50);
            g.floor_depth = g.floor_depth.clamp(0.60, 2.20);
            g.midtone_fullness_zone = g.midtone_fullness_zone.clamp(-0.08, 0.08);
            g.damaged_cutoff_hz = g.damaged_cutoff_hz.clamp(0.0, 48_000.0);
            g.max_waves_per_slice = g.max_waves_per_slice.clamp(16, 400);
            (true, g)
        }
        None => (
            false,
            crate::book_priors::HdrSolidGradingControls::default(),
        ),
    };
    Ok((prior_idx, hdr_enabled, hdr_controls))
}

const MAX_PRESET_JSON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CUES_JSON_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn read_bounded_regular_text(
    path: &Path,
    max_bytes: u64,
    label: &str,
) -> Result<String, String> {
    use std::io::Read;
    let meta = std::fs::metadata(path).map_err(|e| format!("{label} metadata error: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{label} path is not a regular file"));
    }
    if meta.len() > max_bytes {
        return Err(format!(
            "{label} exceeds maximum size limit ({} > {max_bytes} bytes)",
            meta.len()
        ));
    }
    let file = std::fs::File::open(path).map_err(|e| format!("{label} read error: {e}"))?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(1024 * 1024));
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("{label} read error: {e}"))?;
    if (buf.len() as u64) > max_bytes {
        return Err(format!(
            "{label} exceeds maximum size limit ({max_bytes} bytes)"
        ));
    }
    String::from_utf8(buf).map_err(|e| format!("{label} UTF-8 error: {e}"))
}

impl SessionPresetFile {
    /// Atomically serialize and write a settings preset JSON file via `craft-atomic`.
    pub fn write_atomic(&self, out_path: &Path) -> Result<(), String> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|e| format!("Preset serialize error: {e}"))?;
        pipeline::write_bytes_atomic(out_path, &bytes)
            .map_err(|e| format!("Atomic preset save failed: {e}"))
    }

    /// Read and parse a settings preset JSON file from disk.
    pub fn read_from_path(path: &Path) -> Result<Self, String> {
        let raw = read_bounded_regular_text(path, MAX_PRESET_JSON_BYTES, "Preset")?;
        serde_json::from_str(&raw).map_err(|e| format!("Preset parse error: {e}"))
    }
}

/// Canonical manifest (`project.json`) for a standalone native project bundle (`SaveKind::FullSession`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeProjectManifest {
    pub version: u32,
    pub kind: SaveKind,
    pub source_name: String,
    #[serde(default)]
    pub original_source_path: Option<String>,
    pub source_sample_rate: u32,
    pub source_pcm_sha256: String,
    #[serde(default)]
    pub dry_origin: Option<AudioOrigin>,
    #[serde(default)]
    pub dry_pcm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked_anchor_dry_pcm_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmixed_vector_basis_dry_pcm_sha256: Option<String>,
    #[serde(default)]
    pub dry_excerpt_span: Option<[usize; 2]>,
    #[serde(default)]
    pub dry_producing_source_id: Option<String>,
    #[serde(default)]
    pub dry_producing_voicing: Option<VoicingControls>,
    #[serde(default)]
    pub evidence_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_instructions_sha256: Option<String>,
    #[serde(default)]
    pub evidence_capability: Option<SourceAnalysisCapability>,
    #[serde(default)]
    pub capture_pcm_sha256: Option<String>,
    #[serde(default)]
    pub capture_stale: bool,
    #[serde(default)]
    pub capture_producing_config: Option<PostDryPipelineConfig>,
    #[serde(default)]
    pub capture_summary: Option<PipelineStageSummary>,
    pub preset: SessionPresetFile,
}

const PROJECT_BUNDLE_FILENAMES: [&str; 8] = [
    "project.json",
    "source.wav",
    "dry.wav",
    "anchor_dry.wav",
    "unmixed_basis_dry.wav",
    "cues.json",
    "instructions.json",
    "capture.wav",
];

static PROJECT_SAVE_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(super) fn create_private_work_subdir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to prepare parent bundle directory: {e}"))?;
    let pid = std::process::id();
    for _ in 0..16 {
        let seq = PROJECT_SAVE_NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let candidate = parent.join(format!(".{prefix}-{pid}-{seq}"));
        if let Ok(meta) = std::fs::symlink_metadata(&candidate) {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                let _ = std::fs::remove_file(&candidate);
            } else {
                let _ = std::fs::remove_dir_all(&candidate);
            }
        }
        #[cfg(unix)]
        let create_res = {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .recursive(false)
                .mode(0o700)
                .create(&candidate)
        };
        #[cfg(not(unix))]
        let create_res = std::fs::DirBuilder::new()
            .recursive(false)
            .create(&candidate);

        match create_res {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!("Failed to create temporary bundle workspace: {e}"));
            }
        }
    }
    Err("Failed to allocate unique temporary bundle workspace after retries".to_owned())
}

/// Immutable off-thread payload for writing a full native project bundle transactionally (`A01`).
#[derive(Clone)]
pub struct NativeProjectSaveSpec {
    pub dir: PathBuf,
    pub manifest: NativeProjectManifest,
    pub source: Arc<AudioArtifact>,
    pub dry: Option<Arc<AudioArtifact>>,
    pub locked_anchor_dry: Option<Arc<AudioArtifact>>,
    pub unmixed_basis_dry: Option<Arc<AudioArtifact>>,
    pub performance: Option<Arc<Performance>>,
    pub render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
    pub capture: Option<Arc<AudioArtifact>>,
}

impl NativeProjectSaveSpec {
    /// Transactionally write a complete native project generation so any mid-save failure
    /// preserves the prior valid generation untouched (`A01`).
    pub fn write_atomic(&self) -> Result<PathBuf, String> {
        self.write_atomic_inner(None)
    }

    #[cfg(test)]
    pub fn write_atomic_with_failpoint(
        &self,
        fail_after_step: Option<usize>,
    ) -> Result<PathBuf, String> {
        self.write_atomic_inner(fail_after_step)
    }

    fn write_atomic_inner(&self, fail_after_step: Option<usize>) -> Result<PathBuf, String> {
        let check_failpoint = |step: usize| -> Result<(), String> {
            if fail_after_step == Some(step) {
                Err(format!("Injected project save failpoint at step {step}"))
            } else {
                Ok(())
            }
        };

        if let Ok(meta) = std::fs::symlink_metadata(&self.dir) {
            if !meta.is_dir() {
                return Err(
                    "Project destination must be a directory, not an existing file".to_owned(),
                );
            }
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Failed to create project directory: {e}"))?;

        for name in PROJECT_BUNDLE_FILENAMES {
            let slot = self.dir.join(name);
            if let Ok(meta) = std::fs::symlink_metadata(&slot) {
                if meta.is_dir() {
                    return Err(format!(
                        "Refusing to overwrite directory '{name}' inside project folder"
                    ));
                }
            }
        }

        let stage_dir = create_private_work_subdir(&self.dir, "project-stage")?;
        let stage_result = (|| -> Result<Vec<&'static str>, String> {
            let mut staged_non_manifest: Vec<&'static str> = Vec::with_capacity(7);

            pipeline::write_wav_planar_f32_atomic_with_hash(
                &stage_dir.join("source.wav"),
                self.source.sample_rate,
                &self.source.samples,
                self.source.right_samples.as_deref(),
            )
            .map_err(|e| format!("Atomic project source.wav write failed: {e}"))?;
            staged_non_manifest.push("source.wav");
            check_failpoint(1)?;

            if let (Some(dry), Some(perf)) = (&self.dry, &self.performance) {
                pipeline::write_wav_planar_f32_atomic_with_hash(
                    &stage_dir.join("dry.wav"),
                    dry.sample_rate,
                    &dry.samples,
                    dry.right_samples.as_deref(),
                )
                .map_err(|e| format!("Atomic project dry.wav write failed: {e}"))?;
                staged_non_manifest.push("dry.wav");
                check_failpoint(2)?;

                let cue_bytes = serde_json::to_vec_pretty(perf.as_ref())
                    .map_err(|e| format!("Project cues serialize error: {e}"))?;
                pipeline::write_bytes_atomic(&stage_dir.join("cues.json"), &cue_bytes)
                    .map_err(|e| format!("Atomic project cues.json write failed: {e}"))?;
                staged_non_manifest.push("cues.json");
                check_failpoint(3)?;

                if let Some(instr) = self
                    .render_instructions
                    .as_deref()
                    .filter(|i| !i.is_empty())
                {
                    let instr_bytes = serde_json::to_vec_pretty(instr)
                        .map_err(|e| format!("Project instructions serialize error: {e}"))?;
                    pipeline::write_bytes_atomic(
                        &stage_dir.join("instructions.json"),
                        &instr_bytes,
                    )
                    .map_err(|e| format!("Atomic project instructions.json write failed: {e}"))?;
                    staged_non_manifest.push("instructions.json");
                    check_failpoint(4)?;
                }
            }

            if let Some(cap) = &self.capture {
                pipeline::write_wav_planar_f32_atomic_with_hash(
                    &stage_dir.join("capture.wav"),
                    cap.sample_rate,
                    &cap.samples,
                    cap.right_samples.as_deref(),
                )
                .map_err(|e| format!("Atomic project capture.wav write failed: {e}"))?;
                staged_non_manifest.push("capture.wav");
                check_failpoint(5)?;
            }

            if let Some(anchor) = &self.locked_anchor_dry {
                pipeline::write_wav_planar_f32_atomic_with_hash(
                    &stage_dir.join("anchor_dry.wav"),
                    anchor.sample_rate,
                    &anchor.samples,
                    anchor.right_samples.as_deref(),
                )
                .map_err(|e| format!("Atomic project anchor_dry.wav write failed: {e}"))?;
                staged_non_manifest.push("anchor_dry.wav");
            }

            if let Some(basis) = &self.unmixed_basis_dry {
                pipeline::write_wav_planar_f32_atomic_with_hash(
                    &stage_dir.join("unmixed_basis_dry.wav"),
                    basis.sample_rate,
                    &basis.samples,
                    basis.right_samples.as_deref(),
                )
                .map_err(|e| format!("Atomic project unmixed_basis_dry.wav write failed: {e}"))?;
                staged_non_manifest.push("unmixed_basis_dry.wav");
            }

            let manifest_bytes = serde_json::to_vec_pretty(&self.manifest)
                .map_err(|e| format!("Project manifest serialize error: {e}"))?;
            pipeline::write_bytes_atomic(&stage_dir.join("project.json"), &manifest_bytes)
                .map_err(|e| format!("Atomic project.json stage write failed: {e}"))?;
            check_failpoint(6)?;

            Ok(staged_non_manifest)
        })();

        let staged_non_manifest = match stage_result {
            Ok(list) => list,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                return Err(err);
            }
        };

        let backup_dir = match create_private_work_subdir(&self.dir, "project-backup") {
            Ok(d) => d,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                return Err(err);
            }
        };

        let mut backed_up: Vec<&'static str> = Vec::with_capacity(PROJECT_BUNDLE_FILENAMES.len());
        let commit_result = (|| -> Result<PathBuf, String> {
            // Move existing bundle files to backup (project.json first so readers never see a half-backed-up state).
            for name in PROJECT_BUNDLE_FILENAMES {
                let cur = self.dir.join(name);
                if std::fs::symlink_metadata(&cur).is_ok() {
                    std::fs::rename(&cur, backup_dir.join(name)).map_err(|e| {
                        format!("Failed to stage existing {name} into transaction backup: {e}")
                    })?;
                    backed_up.push(name);
                }
            }

            for &name in &staged_non_manifest {
                std::fs::rename(stage_dir.join(name), self.dir.join(name))
                    .map_err(|e| format!("Failed to commit staged {name}: {e}"))?;
            }
            check_failpoint(7)?;

            let manifest_path = self.dir.join("project.json");
            std::fs::rename(stage_dir.join("project.json"), &manifest_path)
                .map_err(|e| format!("Failed to commit staged project.json: {e}"))?;
            check_failpoint(8)?;

            #[cfg(unix)]
            if let Ok(df) = std::fs::File::open(&self.dir) {
                let _ = df.sync_all();
            }

            Ok(manifest_path)
        })();

        match commit_result {
            Ok(manifest_path) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                let _ = std::fs::remove_dir_all(&backup_dir);
                Ok(manifest_path)
            }
            Err(err) => {
                for name in PROJECT_BUNDLE_FILENAMES {
                    let target = self.dir.join(name);
                    if std::fs::symlink_metadata(&target).is_ok() {
                        let _ = std::fs::remove_file(&target);
                    }
                }
                // Restore non-manifest files first and project.json last.
                for &name in backed_up.iter().filter(|&&n| n != "project.json") {
                    let _ = std::fs::rename(backup_dir.join(name), self.dir.join(name));
                }
                if backed_up.contains(&"project.json") {
                    let _ = std::fs::rename(
                        backup_dir.join("project.json"),
                        self.dir.join("project.json"),
                    );
                }
                let _ = std::fs::remove_dir_all(&stage_dir);
                let _ = std::fs::remove_dir_all(&backup_dir);
                Err(err)
            }
        }
    }
}

/// Decoded and SHA-256-verified full native project bundle ready for O(1) UI-thread session restore (`A13`).
pub struct LoadedNativeProject {
    pub dir: PathBuf,
    pub manifest: NativeProjectManifest,
    pub source_artifact: AudioArtifact,
    pub dry_artifact: Option<AudioArtifact>,
    pub locked_anchor_dry_artifact: Option<AudioArtifact>,
    pub unmixed_basis_dry_artifact: Option<AudioArtifact>,
    pub performance: Option<Performance>,
    pub render_instructions: Option<reperform::DryRenderInstructions>,
    pub evidence_sha256: Option<String>,
    pub note_summaries: Arc<[reperform::NoteSummaryReport]>,
    pub capture_artifact: Option<AudioArtifact>,
}

impl LoadedNativeProject {
    /// Read, decode, and verify all SHA-256 digests and note summaries in a native project directory off-thread.
    pub fn read_from_dir(dir: &Path) -> Result<Self, String> {
        let manifest_path = if dir.is_file() {
            dir.to_path_buf()
        } else {
            dir.join("project.json")
        };
        let bundle_dir = manifest_path
            .parent()
            .ok_or_else(|| "Invalid project path".to_owned())?
            .to_path_buf();

        let raw = read_bounded_regular_text(&manifest_path, MAX_PRESET_JSON_BYTES, "project.json")?;
        let manifest: NativeProjectManifest = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid project.json manifest: {e}"))?;
        if manifest.version != 1 && manifest.version != 2 {
            return Err(format!(
                "Unsupported project schema version {}",
                manifest.version
            ));
        }
        if manifest.kind != SaveKind::FullSession || manifest.preset.kind != SaveKind::FullSession {
            return Err("Project manifest must declare kind 'full_session'".to_owned());
        }

        let (src_art, _) = load_validated_wav_artifact(&bundle_dir.join("source.wav"), 1)?;
        if src_art.sample_rate != manifest.source_sample_rate {
            return Err(format!(
                "Project source.wav sample rate mismatch (got {}, expected {})",
                src_art.sample_rate, manifest.source_sample_rate
            ));
        }
        if src_art.sha256 != manifest.source_pcm_sha256 {
            return Err("Project source.wav PCM SHA-256 mismatch".to_owned());
        }

        let (dry_artifact, performance, render_instructions, evidence_sha256, note_summaries) =
            if let Some(expected_dry_sha) = &manifest.dry_pcm_sha256 {
                let (dry_art, _) = load_validated_wav_artifact(&bundle_dir.join("dry.wav"), 2)?;
                if dry_art.sample_rate != src_art.sample_rate {
                    return Err(format!(
                        "Project dry.wav sample rate mismatch (got {}, expected {})",
                        dry_art.sample_rate, src_art.sample_rate
                    ));
                }
                if &dry_art.sha256 != expected_dry_sha {
                    return Err("Project dry.wav PCM SHA-256 mismatch".to_owned());
                }
                let cues_raw = read_bounded_regular_text(
                    &bundle_dir.join("cues.json"),
                    MAX_CUES_JSON_BYTES,
                    "Project cues.json",
                )?;
                let perf: Performance = serde_json::from_str(&cues_raw)
                    .map_err(|e| format!("Invalid project cues.json: {e}"))?;
                if perf.rate() != src_art.sample_rate {
                    return Err(format!(
                        "Project cues.json sample rate mismatch (got {}, expected {})",
                        perf.rate(),
                        src_art.sample_rate
                    ));
                }
                perf.validate_source_free_packet()
                    .map_err(|e| format!("Project cues failed source-free validation: {e}"))?;
                let ev_sha = perf
                    .evidence_sha256()
                    .map_err(|e| format!("Project cues digest failed: {e}"))?;
                if let Some(expected_ev) = &manifest.evidence_sha256 {
                    if &ev_sha != expected_ev {
                        return Err("Project cues.json evidence SHA-256 mismatch".to_owned());
                    }
                }

                let instr_path = bundle_dir.join("instructions.json");
                let instr = if let Some(expected_instr_sha) = &manifest.render_instructions_sha256 {
                    let instr_raw = read_bounded_regular_text(
                        &instr_path,
                        MAX_PRESET_JSON_BYTES,
                        "Project instructions.json",
                    )?;
                    let parsed: reperform::DryRenderInstructions = serde_json::from_str(&instr_raw)
                        .map_err(|e| format!("Invalid project instructions.json: {e}"))?;
                    parsed
                        .validate_for(&perf, Some(&ev_sha))
                        .map_err(|e| format!("Project instructions validation failed: {e}"))?;
                    let got_sha = parsed
                        .instructions_sha256()
                        .map_err(|e| format!("Project instructions digest failed: {e}"))?;
                    if &got_sha != expected_instr_sha {
                        return Err(
                            "Project instructions.json SHA-256 mismatch against manifest"
                                .to_owned(),
                        );
                    }
                    Some(parsed)
                } else if manifest.version >= 2 && instr_path.exists() {
                    return Err(
                        "Project instructions.json present without render_instructions_sha256 in project.json"
                            .to_owned(),
                    );
                } else {
                    None
                };

                let prod_voicing = manifest
                    .dry_producing_voicing
                    .as_ref()
                    .unwrap_or(&manifest.preset.voicing);
                let summaries: Arc<[reperform::NoteSummaryReport]> =
                    Arc::from(perf.summarize_notes_with_context(prod_voicing, instr.as_ref()));
                (Some(dry_art), Some(perf), instr, Some(ev_sha), summaries)
            } else {
                (None, None, None, None, Arc::from([]))
            };

        let locked_anchor_dry_artifact = if let Some(expected_anchor_sha) =
            &manifest.locked_anchor_dry_pcm_sha256
        {
            let (anchor_art, _) =
                load_validated_wav_artifact(&bundle_dir.join("anchor_dry.wav"), 4)?;
            if &anchor_art.sha256 != expected_anchor_sha {
                return Err("Project anchor_dry.wav PCM SHA-256 mismatch".to_owned());
            }
            if dry_artifact.as_ref().is_some_and(|dry_art| {
                anchor_art.sample_rate != dry_art.sample_rate || anchor_art.frames != dry_art.frames
            }) {
                return Err("Project anchor_dry.wav dimensions do not match dry.wav".to_owned());
            }
            Some(anchor_art)
        } else {
            None
        };

        let unmixed_basis_dry_artifact = if let Some(expected_basis_sha) =
            &manifest.unmixed_vector_basis_dry_pcm_sha256
        {
            let (basis_art, _) =
                load_validated_wav_artifact(&bundle_dir.join("unmixed_basis_dry.wav"), 5)?;
            if &basis_art.sha256 != expected_basis_sha {
                return Err("Project unmixed_basis_dry.wav PCM SHA-256 mismatch".to_owned());
            }
            if dry_artifact.as_ref().is_some_and(|dry_art| {
                basis_art.sample_rate != dry_art.sample_rate || basis_art.frames != dry_art.frames
            }) {
                return Err(
                    "Project unmixed_basis_dry.wav dimensions do not match dry.wav".to_owned(),
                );
            }
            Some(basis_art)
        } else {
            None
        };

        let capture_artifact = if let Some(expected_cap_sha) = &manifest.capture_pcm_sha256 {
            let Some(dry_art) = dry_artifact.as_ref() else {
                return Err(
                    "Project capture.wav present without required dry.wav parent artifact"
                        .to_owned(),
                );
            };
            let (cap_art, _) = load_validated_wav_artifact(&bundle_dir.join("capture.wav"), 3)?;
            if &cap_art.sha256 != expected_cap_sha {
                return Err("Project capture.wav PCM SHA-256 mismatch".to_owned());
            }
            if cap_art.sample_rate != src_art.sample_rate
                || cap_art.sample_rate != dry_art.sample_rate
            {
                return Err(format!(
                    "Project capture.wav sample rate ({}) does not match source/dry sample rate ({})",
                    cap_art.sample_rate, src_art.sample_rate
                ));
            }
            Some(cap_art)
        } else {
            None
        };

        Ok(Self {
            dir: bundle_dir,
            manifest,
            source_artifact: src_art,
            dry_artifact,
            locked_anchor_dry_artifact,
            unmixed_basis_dry_artifact,
            performance,
            render_instructions,
            evidence_sha256,
            note_summaries,
            capture_artifact,
        })
    }
}
