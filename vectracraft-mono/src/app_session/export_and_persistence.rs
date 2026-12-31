// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Atomic export preflight, preset/project save-load, and engine snapshot spoke.
use super::*;
use crate::digest;

impl AppSession {
    // ---------- Atomic export & honest preset persistence ----------

    /// Shared non-destructive export preflight protecting both the external original source WAV
    /// and any active project bundle `source.wav` across WAV, DAW bundle, report, and preset exports (`A02`).
    pub fn preflight_export_paths(&self, destinations: &[PathBuf]) -> Result<(), String> {
        let protected = self.protected_source_paths();
        if protected.is_empty() {
            return Ok(());
        }
        for dst in destinations {
            for src_path in &protected {
                if paths_refer_to_same_file(src_path, dst) {
                    return Err(
                        "Refusing to overwrite the original source recording; choose a new export path"
                            .to_owned(),
                    );
                }
            }
        }
        Ok(())
    }

    /// Preflight all target files inside a DAW interchange bundle directory against the
    /// loaded original source recording before creating or modifying any files (Audit H02).
    pub fn preflight_daw_bundle_export(
        &self,
        out_dir: &Path,
        target: crate::daw_bridge::EditorTarget,
        stem_slugs: &[&str],
    ) -> Result<(), String> {
        let mut planned = Vec::with_capacity(stem_slugs.len() + 8);
        let stem_subdir = target.stem_subdir();
        for slug in stem_slugs {
            planned.push(out_dir.join(stem_subdir).join(format!("{slug}.wav")));
        }
        for meta in [
            "vectracraft-state.json",
            "interchange-receipt.json",
            "markers.csv",
            "markers.json",
            "README.txt",
        ] {
            planned.push(out_dir.join(meta));
        }
        self.preflight_export_paths(&planned)
    }

    /// Atomically export the explicitly selected current artifact via `craft-atomic`
    /// (`pipeline::write_wav_f32_atomic_with_hash`).
    /// Blocks stale capture exports and refuses overwriting the loaded original WAV.
    pub fn export_artifact_atomic(
        &self,
        target: ExportTarget,
        out_path: &Path,
    ) -> Result<ExportReceiptInfo, String> {
        self.preflight_export_paths(&[out_path.to_path_buf()])?;
        let artifact = match target {
            ExportTarget::Dry => self
                .dry
                .as_ref()
                .ok_or_else(|| "No dry artifact available to export".to_owned())?,
            ExportTarget::CurrentCapture => {
                if self.capture_stale {
                    return Err(
                        "Post-dry capture is stale after recent edits or stage changes; re-render Stages 3-5 before exporting capture"
                            .to_owned(),
                    );
                }
                self.capture
                    .as_ref()
                    .ok_or_else(|| "No current post-dry capture available to export".to_owned())?
            }
        };

        let wav = pipeline::write_wav_planar_f32_atomic_with_hash(
            out_path,
            artifact.sample_rate,
            &artifact.samples,
            artifact.right_samples.as_deref(),
        )
        .map_err(|e| format!("Atomic WAV export failed: {e}"))?;

        Ok(ExportReceiptInfo {
            target,
            artifact_id: artifact.id,
            artifact_sha256: artifact.sha256.clone(),
            wav,
            path: out_path.to_path_buf(),
        })
    }

    /// Atomically export the true delivery-recipe Master WAV (`16/24/32-bit`, target `LUFS`, `dBTP` ceiling,
    /// stereo `L/R` or mono) AND write the companion `.before_after_proof.html` + `.before_after_proof.json`
    /// receipt bundle proving exact `Layer 1 Raw -> Layer 2 Live Grade` deltas.
    pub fn export_live_graded_master_and_receipt_atomic(
        &mut self,
        out_wav_path: &Path,
    ) -> Result<(PathBuf, PathBuf), String> {
        let before = self
            .source
            .clone()
            .ok_or_else(|| "Load a source WAV before exporting a Master WAV Receipt".to_owned())?;
        let parent = out_wav_path.parent().unwrap_or_else(|| Path::new("."));
        let stem = out_wav_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("vectracraft_master");
        let planned = vec![
            out_wav_path.to_path_buf(),
            parent.join(format!("{stem}.before_after_proof.json")),
            parent.join(format!("{stem}.before_after_proof.html")),
        ];
        self.preflight_export_paths(&planned)?;

        let basis = self
            .capture
            .as_ref()
            .filter(|_| !self.capture_stale)
            .or(self.dry.as_ref())
            .unwrap_or(&before)
            .clone();
        let (master_l, master_r, comparison) =
            super::live_vector_grade::render_live_graded_stereo_buffers(
                &before,
                &basis,
                &self.fault_scan,
                self.expressive_dials,
                self.grade_nodes,
                super::live_vector_grade::LiveGradeMonitorMode::MasterDeliveryRecipe,
                super::live_vector_grade::TransducerPreviewTarget::StudioNeutral,
            );
        self.last_layer_comparison = Some(comparison);

        let is_stereo = basis.is_true_stereo() || before.is_true_stereo();
        let wav_receipt = pipeline::write_wav_planar_f32_atomic_with_hash(
            out_wav_path,
            basis.sample_rate,
            &master_l,
            is_stereo.then_some(master_r.as_slice()),
        )
        .map_err(|e| format!("Master WAV atomic export failed: {e}"))?;

        let pcm_sha = if is_stereo {
            super::artifact_import::sha256_planar_stereo_f32_slices(&master_l, &master_r)
        } else {
            sha256_f32_slice(&master_l)
        };
        let _ = wav_receipt;
        super::layer_export_receipt::write_before_after_export_proof_bundle(
            out_wav_path,
            &before,
            &master_l,
            is_stereo.then_some(master_r.as_slice()),
            &pcm_sha,
            self.expressive_dials,
            self.grade_nodes,
            &comparison,
        )
    }

    /// Build the in-memory `SessionPresetFile` snapshot for off-thread serialization (Audit M05).
    pub fn build_preset_file(&self) -> SessionPresetFile {
        let book_prior_id = self
            .book_prior_override_idx
            .and_then(|i| crate::book_priors::CATALOG_204.get(i))
            .map(|p| p.id.to_owned());
        let hdr_solid_grading = self.hdr_solid_enabled.then_some(self.hdr_solid_controls);
        let realtime_sliders = (self.realtime_sliders
            != crate::book_priors::RealtimeSliderParams::default())
        .then_some(self.realtime_sliders);
        SessionPresetFile {
            version: 2,
            kind: SaveKind::SettingsPreset,
            source_path: self.source_path.as_ref().map(|p| p.display().to_string()),
            source_sha256: self.source.as_ref().map(|s| s.sha256.clone()),
            dry_sha256: self.dry.as_ref().map(|d| d.sha256.clone()),
            approved_dry_sha256: self.dry_review.approved_dry_sha256.clone(),
            selected_source_id: self.current_source_entry().id.clone(),
            book_prior_id,
            voicing: self.voicing.clone(),
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive,
            room_enabled: self.room_enabled,
            rig: self.rig.clone(),
            plugin_slot: self.plugin_slot.clone(),
            hdr_solid_grading,
            realtime_sliders,
            vector_region_pins: self.vector_region_pins.clone(),
            selection: self.selection,
            marquee_hz: self.marquee_hz,
            region_edit_draft: self.region_edit_draft.clone(),
            dry_checklist: self.dry_review.checklist,
        }
    }

    /// Save current settings atomically, explicitly labeled as `SaveKind::SettingsPreset`
    /// (since no raw audio PCM is embedded in the JSON file).
    pub fn save_preset_atomic(&self, out_path: &Path) -> Result<(), String> {
        self.preflight_export_paths(&[out_path.to_path_buf()])?;
        self.build_preset_file().write_atomic(out_path)
    }

    /// Load a settings preset file without faking audio or carrying over unverified approval.
    /// Validates kind, source ID, rig geometry/slot bounds, and numeric finiteness BEFORE
    /// mutating the live session (Audit R04).
    pub fn load_preset_file(&mut self, path: &Path) -> Result<SaveKind, String> {
        let doc = SessionPresetFile::read_from_path(path)?;
        self.apply_preset_file(doc)
    }

    /// Validate and apply an already-parsed `SessionPresetFile` (used by off-thread loaders, Audit M05).
    pub fn apply_preset_file(&mut self, doc: SessionPresetFile) -> Result<SaveKind, String> {
        if doc.version != 2 {
            return Err(format!("Unsupported preset schema version {}", doc.version));
        }
        if doc.kind != SaveKind::SettingsPreset {
            return Err(
                "This file declares kind 'full_session', which cannot be restored by settings-only preset load without verified audio assets."
                    .to_owned(),
            );
        }
        let Some(source_idx) = self
            .sources
            .iter()
            .position(|s| s.id == doc.selected_source_id)
        else {
            return Err(format!(
                "Unknown source catalog ID '{}' in preset file",
                doc.selected_source_id
            ));
        };
        let (prior_idx, hdr_enabled, hdr_controls) =
            validate_preset_prior_and_hdr(doc.book_prior_id.as_deref(), doc.hdr_solid_grading)?;
        let (validated_sliders, validated_pins) =
            validate_preset_sliders_and_pins(doc.realtime_sliders, &doc.vector_region_pins)?;
        if !doc.preamp_drive.is_finite() {
            return Err("Preset preamp_drive must be finite".to_owned());
        }
        if !doc.voicing.profile_guidance_strength.is_finite()
            || doc
                .voicing
                .noise_reduction_override
                .is_some_and(|v| !v.is_finite())
            || doc
                .voicing
                .smooth_hf_override
                .is_some_and(|v| !v.is_finite())
        {
            return Err("Preset voicing parameters must be finite".to_owned());
        }
        doc.plugin_slot
            .validate()
            .map_err(|e| format!("Invalid plugin slot in preset file: {e}"))?;
        validate_preset_selection_and_region_draft(&doc, "preset file")?;
        let mut validated_rig = doc.rig;
        validated_rig.source_index = source_idx;
        validated_rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| format!("Invalid studio rig in preset file: {e}"))?;

        let mut voicing = doc.voicing;
        voicing.profile_guidance_strength = voicing.profile_guidance_strength.clamp(0.0, 1.0);

        self.history.push(self.snapshot());
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.selected_source_idx = source_idx;
        self.book_prior_override_idx = prior_idx;
        self.voicing = voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = voicing;
        self.candidate_preview = None;
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
        self.invalidate_cached_hdr_stems();
        self.mic_enabled = doc.mic_enabled;
        self.preamp_drive = doc.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = doc.room_enabled;
        self.rig = validated_rig;
        self.plugin_slot = doc.plugin_slot;
        self.hdr_solid_enabled = hdr_enabled;
        self.hdr_solid_controls = hdr_controls;
        self.realtime_sliders = validated_sliders;
        self.realtime_slider_bus.store(validated_sliders);
        if self.dry.as_ref().map(|d| d.sha256.as_str()) == doc.dry_sha256.as_deref()
            && doc.dry_sha256.is_some()
        {
            self.vector_region_pins = validated_pins;
        } else {
            self.vector_region_pins.clear();
        }
        self.selection = doc.selection;
        self.marquee_hz = doc.marquee_hz;
        self.region_edit_draft = doc.region_edit_draft;
        if let Some(perf) = &self.performance {
            self.note_summaries =
                Arc::from(perf.summarize_notes_with_context(
                    &self.voicing,
                    self.render_instructions.as_deref(),
                ));
        }

        // Only retain approval if the loaded preset matches the EXACT active dry SHA-256 already in memory.
        let current_dry_hash = self.dry.as_ref().map(|d| d.sha256.as_str());
        if current_dry_hash.is_some()
            && current_dry_hash == doc.approved_dry_sha256.as_deref()
            && doc.dry_checklist.all_passed()
        {
            self.dry_review = DryReviewRecord {
                checklist: doc.dry_checklist,
                approved_dry_sha256: doc.approved_dry_sha256,
            };
        } else {
            self.dry_review.clear();
        }
        self.recompute_capture_staleness();
        self.recompute_vector_diagnostics();
        Ok(doc.kind)
    }

    /// Build a full native project bundle save specification (`SaveKind::FullSession`) for
    /// off-thread transactional serialization (`A01`), permitting same-bundle resaves while
    /// strictly refusing any path or alias that would overwrite the external original WAV (`A02`).
    pub fn build_project_save_spec(&self, dir: &Path) -> Result<NativeProjectSaveSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Load or generate audio before saving a native project".to_owned())?;
        if let Ok(meta) = std::fs::symlink_metadata(dir) {
            if !meta.is_dir() {
                return Err(
                    "Project destination must be a folder path, not an existing file".to_owned(),
                );
            }
        }

        let planned = [
            dir.join("project.json"),
            dir.join("source.wav"),
            dir.join("dry.wav"),
            dir.join("anchor_dry.wav"),
            dir.join("unmixed_basis_dry.wav"),
            dir.join("cues.json"),
            dir.join("instructions.json"),
            dir.join("capture.wav"),
        ];

        // External original source recording is ALWAYS off-limits, even via symlink/hardlink alias.
        if let Some(orig) = &self.original_source_path {
            if paths_refer_to_same_file(orig, dir)
                || planned
                    .iter()
                    .any(|dst| paths_refer_to_same_file(orig, dst))
            {
                return Err(
                    "Refusing to overwrite the original source recording; choose a dedicated project folder"
                        .to_owned(),
                );
            }
        }

        let is_same_owned_bundle = self
            .project_bundle_dir
            .as_deref()
            .is_some_and(|bundle| paths_refer_to_same_file(bundle, dir));
        if !is_same_owned_bundle {
            if let Some(cur_src) = &self.source_path {
                if paths_refer_to_same_file(cur_src, dir)
                    || planned
                        .iter()
                        .any(|dst| paths_refer_to_same_file(cur_src, dst))
                {
                    return Err(
                        "Refusing to overwrite the original source recording; choose a dedicated project folder"
                            .to_owned(),
                    );
                }
            }
        }

        let mut preset = self.build_preset_file();
        preset.kind = SaveKind::FullSession;
        preset.source_path = self
            .original_source_path
            .as_ref()
            .or(self.source_path.as_ref())
            .map(|p| p.display().to_string());

        let (dry_for_save, perf_for_save, instr_for_save, instr_sha) =
            match (&self.dry, &self.performance) {
                (Some(d), Some(p)) => {
                    let clean_instr = self.render_instructions.clone().filter(|i| !i.is_empty());
                    let sha = match clean_instr.as_deref() {
                        Some(instr) => Some(
                            instr
                                .instructions_sha256()
                                .map_err(|e| format!("Render instructions digest failed: {e}"))?,
                        ),
                        None => None,
                    };
                    (Some(d.clone()), Some(p.clone()), clean_instr, sha)
                }
                _ => (None, None, None, None),
            };

        let locked_anchor_for_save = match (&dry_for_save, &self.locked_vector_anchor_dry) {
            (Some(d), Some(a))
                if a.sha256 != d.sha256
                    && a.sample_rate == d.sample_rate
                    && a.frames == d.frames =>
            {
                Some(a.clone())
            }
            _ => None,
        };
        let unmixed_basis_for_save = match (&dry_for_save, &self.unmixed_vector_basis_dry) {
            (Some(d), Some(b))
                if b.sha256 != d.sha256
                    && (!self.vector_region_pins.is_empty()
                        || locked_anchor_for_save
                            .as_ref()
                            .is_none_or(|a| a.sha256 != b.sha256))
                    && b.sample_rate == d.sample_rate
                    && b.frames == d.frames =>
            {
                Some(b.clone())
            }
            _ => None,
        };

        let manifest = NativeProjectManifest {
            version: 2,
            kind: SaveKind::FullSession,
            source_name: self
                .source_name
                .clone()
                .unwrap_or_else(|| "source.wav".to_owned()),
            original_source_path: self
                .original_source_path
                .as_ref()
                .map(|p| p.display().to_string()),
            source_sample_rate: source.sample_rate,
            source_pcm_sha256: source.sha256.clone(),
            dry_origin: dry_for_save.as_ref().map(|d| d.origin),
            dry_pcm_sha256: dry_for_save.as_ref().map(|d| d.sha256.clone()),
            locked_anchor_dry_pcm_sha256: locked_anchor_for_save.as_ref().map(|a| a.sha256.clone()),
            unmixed_vector_basis_dry_pcm_sha256: unmixed_basis_for_save
                .as_ref()
                .map(|b| b.sha256.clone()),
            dry_excerpt_span: self.dry_excerpt_span,
            dry_producing_source_id: self
                .dry_producing_config
                .as_ref()
                .map(|c| c.source_id.clone()),
            dry_producing_voicing: self
                .dry_producing_config
                .as_ref()
                .map(|c| c.voicing.clone()),
            evidence_sha256: self.evidence_sha256.clone(),
            render_instructions_sha256: instr_sha,
            evidence_capability: self.evidence_capability,
            capture_pcm_sha256: self.capture.as_ref().map(|c| c.sha256.clone()),
            capture_stale: self.capture_stale,
            capture_producing_config: self.capture_producing_config.clone(),
            capture_summary: self.capture_summary.clone(),
            preset,
        };

        Ok(NativeProjectSaveSpec {
            dir: dir.to_path_buf(),
            manifest,
            source,
            dry: dry_for_save,
            locked_anchor_dry: locked_anchor_for_save,
            unmixed_basis_dry: unmixed_basis_for_save,
            performance: perf_for_save,
            render_instructions: instr_for_save,
            capture: self.capture.clone(),
        })
    }

    /// Validate and atomically restore a decoded `LoadedNativeProject` (`SaveKind::FullSession`),
    /// rebinding pre-hashed `AudioArtifact`s in O(1) without UI-thread re-hashing (`A13`).
    pub fn apply_loaded_project(&mut self, loaded: LoadedNativeProject) -> Result<(), String> {
        let doc = loaded.manifest.preset;
        if doc.version != 2 || doc.kind != SaveKind::FullSession {
            return Err("Invalid preset header inside native project bundle".to_owned());
        }
        let Some(source_idx) = self
            .sources
            .iter()
            .position(|s| s.id == doc.selected_source_id)
        else {
            return Err(format!(
                "Unknown source catalog ID '{}' in project bundle",
                doc.selected_source_id
            ));
        };
        let (prior_idx, hdr_enabled, hdr_controls) =
            validate_preset_prior_and_hdr(doc.book_prior_id.as_deref(), doc.hdr_solid_grading)?;
        let (validated_sliders, validated_pins) =
            validate_preset_sliders_and_pins(doc.realtime_sliders, &doc.vector_region_pins)?;
        if !doc.preamp_drive.is_finite()
            || !doc.voicing.profile_guidance_strength.is_finite()
            || doc
                .voicing
                .noise_reduction_override
                .is_some_and(|v| !v.is_finite())
            || doc
                .voicing
                .smooth_hf_override
                .is_some_and(|v| !v.is_finite())
        {
            return Err("Project voicing/preamp parameters must be finite".to_owned());
        }
        doc.plugin_slot
            .validate()
            .map_err(|e| format!("Invalid plugin slot in project bundle: {e}"))?;
        validate_preset_selection_and_region_draft(&doc, "project bundle")?;
        if let Some([s0, s1]) = loaded.manifest.dry_excerpt_span {
            if s0 > s1 || s1 > loaded.source_artifact.frames {
                return Err(format!(
                    "Invalid dry_excerpt_span [{s0}, {s1}] for {}-frame project source",
                    loaded.source_artifact.frames
                ));
            }
        }
        let mut validated_rig = doc.rig;
        validated_rig.source_index = source_idx;
        validated_rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| format!("Invalid studio rig in project bundle: {e}"))?;

        let mut voicing = doc.voicing;
        voicing.profile_guidance_strength = voicing.profile_guidance_strength.clamp(0.0, 1.0);

        let src_id = self.allocate_artifact_id();
        let src_cfg_hash = digest::sha256(
            format!(
                "project-source:{}:{}hz",
                loaded.manifest.source_name, loaded.manifest.source_sample_rate
            )
            .as_bytes(),
        );
        let src_art = Arc::new(loaded.source_artifact.rebind_provenance(
            src_id,
            AudioOrigin::OriginalSource,
            None,
            src_cfg_hash,
        ));

        let (dry_art, perf_arc, instr_arc, ev_sha, note_summaries, dry_prod) =
            if let (Some(dry_loaded), Some(perf)) = (loaded.dry_artifact, loaded.performance) {
                let dry_id = self.allocate_artifact_id();
                let origin = match loaded.manifest.dry_origin {
                    Some(AudioOrigin::Stage2SurgicalDry) => AudioOrigin::Stage2SurgicalDry,
                    _ => AudioOrigin::Stage1Dry,
                };
                let prod_src_id = loaded
                    .manifest
                    .dry_producing_source_id
                    .unwrap_or_else(|| doc.selected_source_id.clone());
                let prod_src_idx = self
                    .sources
                    .iter()
                    .position(|s| s.id == prod_src_id)
                    .unwrap_or(source_idx);
                let prod_voicing = loaded
                    .manifest
                    .dry_producing_voicing
                    .unwrap_or_else(|| voicing.clone());
                let clean_instr = loaded.render_instructions.filter(|i| !i.is_empty());
                let prod_digest = Self::dry_config_digest_parts(
                    &prod_src_id,
                    &prod_voicing,
                    clean_instr.as_ref(),
                );
                let d_art = Arc::new(dry_loaded.rebind_provenance(
                    dry_id,
                    origin,
                    Some(src_id),
                    prod_digest.clone(),
                ));
                let ev = match loaded.evidence_sha256 {
                    Some(s) => s,
                    None => perf
                        .evidence_sha256()
                        .map_err(|e| format!("Evidence digest error: {e}"))?,
                };
                (
                    Some(d_art),
                    Some(Arc::new(perf)),
                    clean_instr.map(Arc::new),
                    Some(ev),
                    loaded.note_summaries,
                    Some(DryProducingConfig {
                        source_idx: prod_src_idx,
                        source_id: prod_src_id,
                        voicing: prod_voicing,
                        config_digest: prod_digest,
                    }),
                )
            } else {
                (None, None, None, None, Arc::from([]), None)
            };

        let anchor_art = match (&dry_art, loaded.locked_anchor_dry_artifact) {
            (Some(_), Some(anchor_loaded)) => {
                let anchor_id = self.allocate_artifact_id();
                let anchor_cfg = dry_prod
                    .as_ref()
                    .map(|p| p.config_digest.clone())
                    .unwrap_or_else(|| "restored-locked-anchor".to_owned());
                Some(Arc::new(anchor_loaded.rebind_provenance(
                    anchor_id,
                    AudioOrigin::Stage1Dry,
                    Some(src_id),
                    anchor_cfg,
                )))
            }
            (Some(d), None) => Some(d.clone()),
            (None, _) => None,
        };
        let unmixed_basis_art = match (&dry_art, loaded.unmixed_basis_dry_artifact) {
            (Some(_), Some(basis_loaded)) => {
                let basis_id = self.allocate_artifact_id();
                let basis_cfg = dry_prod
                    .as_ref()
                    .map(|p| p.config_digest.clone())
                    .unwrap_or_else(|| "restored-unmixed-basis".to_owned());
                Some(Arc::new(basis_loaded.rebind_provenance(
                    basis_id,
                    if validated_pins.is_empty() {
                        AudioOrigin::Stage1Dry
                    } else {
                        AudioOrigin::Stage2SurgicalDry
                    },
                    Some(src_id),
                    basis_cfg,
                )))
            }
            _ if validated_sliders != crate::book_priors::RealtimeSliderParams::default() => {
                anchor_art.clone().or_else(|| dry_art.clone())
            }
            _ => dry_art.clone(),
        };

        let restored_prior_id: &'static str = match prior_idx {
            Some(idx) => crate::book_priors::CATALOG_204[idx].id,
            None => {
                let src_entry = &self.sources[source_idx];
                crate::book_priors::bridge_legacy_studio_source(&src_entry.id)
                    .or_else(|| crate::book_priors::bridge_legacy_studio_source(&src_entry.name))
                    .unwrap_or(&crate::book_priors::CATALOG_204[0])
                    .id
            }
        };
        let cap_art = if let Some(cap_loaded) = loaded.capture_artifact {
            let cap_id = self.allocate_artifact_id();
            let cap_cfg_digest = loaded
                .manifest
                .capture_producing_config
                .as_ref()
                .map(|cfg| {
                    let hdr = hdr_enabled.then_some((restored_prior_id, &hdr_controls));
                    Self::post_dry_config_digest_parts(cfg, hdr)
                })
                .unwrap_or_else(|| "restored-capture".to_owned());
            Some(Arc::new(cap_loaded.rebind_provenance(
                cap_id,
                AudioOrigin::PostDryCapture,
                dry_art.as_ref().map(|d| d.id),
                cap_cfg_digest,
            )))
        } else {
            None
        };

        let bundle_source = loaded.dir.join("source.wav");
        let orig_external = loaded
            .manifest
            .original_source_path
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| !paths_refer_to_same_file(p, &bundle_source));

        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        let restored_inspection = compute_import_inspection(
            &loaded.manifest.source_name,
            &src_art,
            src_art.channels,
            32,
            "32-bit IEEE Float (Project Bundle)",
        );
        self.project_bundle_dir = Some(loaded.dir);
        self.source_path = Some(bundle_source);
        self.original_source_path = orig_external;
        self.source_name = Some(loaded.manifest.source_name);
        self.source = Some(src_art.clone());
        self.import_inspection = Some(restored_inspection);
        self.fallback_visual_pyramid = dry_art
            .as_ref()
            .or(Some(&src_art))
            .map(|a| build_quick_visual_pyramid(&a.samples));
        self.dry = dry_art.clone();
        self.locked_vector_anchor_dry = anchor_art;
        self.unmixed_vector_basis_dry = unmixed_basis_art;
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.dry_producing_config = dry_prod;
        self.dry_excerpt_span = loaded.manifest.dry_excerpt_span;
        self.candidate_preview = None;
        self.performance = perf_arc;
        self.render_instructions = instr_arc;
        self.note_summaries = note_summaries;
        self.evidence_sha256 = ev_sha;
        self.evidence_capability = loaded.manifest.evidence_capability;
        self.capture = cap_art;
        self.capture_producing_config = loaded.manifest.capture_producing_config;
        self.capture_summary = loaded.manifest.capture_summary;
        self.selected_source_idx = source_idx;
        self.book_prior_override_idx = prior_idx;
        self.selected_note_idx = 0;
        self.voicing = voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = voicing;
        self.mic_enabled = doc.mic_enabled;
        self.preamp_drive = doc.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = doc.room_enabled;
        self.rig = validated_rig;
        self.plugin_slot = doc.plugin_slot;
        self.hdr_solid_enabled = hdr_enabled;
        self.hdr_solid_controls = hdr_controls;
        self.last_hdr_solid_telemetry = None;
        self.realtime_sliders = validated_sliders;
        self.realtime_slider_bus.store(validated_sliders);
        self.vector_region_pins = if dry_art.is_some() {
            validated_pins
        } else {
            Vec::new()
        };
        self.selection = doc.selection;
        self.marquee_hz = doc.marquee_hz;
        self.region_edit_draft = doc.region_edit_draft;
        self.last_region_edit = None;
        self.history.clear();

        let cur_dry_sha = self.dry.as_ref().map(|d| d.sha256.as_str());
        if cur_dry_sha.is_some()
            && cur_dry_sha == doc.approved_dry_sha256.as_deref()
            && doc.dry_checklist.all_passed()
        {
            self.dry_review = DryReviewRecord {
                checklist: doc.dry_checklist,
                approved_dry_sha256: doc.approved_dry_sha256,
            };
        } else {
            self.dry_review.clear();
        }
        self.recompute_capture_staleness();
        if loaded.manifest.capture_stale {
            self.capture_stale = true;
        }

        self.display.take = if self.capture.is_some() && !self.capture_stale {
            DisplayTake::Capture
        } else if self.dry.is_some() {
            DisplayTake::Dry
        } else {
            DisplayTake::Original
        };
        let dur = self
            .active_display_artifact()
            .unwrap_or(src_art)
            .duration_s()
            .max(0.01);
        self.display.view_range = [0.0, dur];
        self.recompute_vector_diagnostics();
        Ok(())
    }

    /// Build a live, UI-free DAW plugin [`pipeline::EngineStateSnapshot`] directly from the
    /// current session parameters (never fabricating defaults when real state exists).
    pub fn engine_state_snapshot(&self) -> pipeline::EngineStateSnapshot {
        let mut post_dry = self.post_dry_config();
        post_dry.rig.source_index = self
            .selected_source_idx
            .min(self.sources.len().saturating_sub(1));
        post_dry.rig.clamp_all();
        pipeline::EngineStateSnapshot {
            version: 1,
            voicing: self.voicing.clone(),
            post_dry,
        }
    }

    /// Build a DAW [`pipeline::EngineStateSnapshot`] bound strictly to the immutable producing
    /// configuration of the exported audio artifacts rather than pending UI controls (Audit H04).
    pub fn exported_engine_state_snapshot(
        &self,
        include_capture: bool,
    ) -> Result<pipeline::EngineStateSnapshot, String> {
        if self.dry.is_none() {
            return Err(
                "No dry artifact available; regenerate Stage 1 before exporting DAW state"
                    .to_owned(),
            );
        }
        let dry_prod = self.dry_producing_config.as_ref().ok_or_else(|| {
            "Dry producing configuration metadata missing for exported revision".to_owned()
        })?;
        let mut post_dry = if include_capture {
            if self.capture_stale {
                return Err(
                    "Post-dry capture is stale; re-render Stages 3-5 before exporting capture state"
                        .to_owned(),
                );
            }
            if self.capture.is_none() {
                return Err("No post-dry capture artifact available to export".to_owned());
            }
            self.capture_producing_config.clone().ok_or_else(|| {
                "Capture producing configuration metadata missing for exported revision".to_owned()
            })?
        } else {
            let mut dry_only = PostDryPipelineConfig {
                mic_enabled: false,
                preamp_drive: 0.0,
                room_enabled: false,
                rig: StudioRig::sm7b_foam_reference(),
                plugin_slot: PluginSlotConfig::default(),
            };
            dry_only.rig.source_index = dry_prod
                .source_idx
                .min(self.sources.len().saturating_sub(1));
            dry_only
        };
        post_dry.rig.source_index = dry_prod
            .source_idx
            .min(self.sources.len().saturating_sub(1));
        post_dry.rig.clamp_all();
        Ok(pipeline::EngineStateSnapshot {
            version: 1,
            voicing: dry_prod.voicing.clone(),
            post_dry,
        })
    }

    /// Apply a validated DAW plugin [`pipeline::EngineStateSnapshot`] onto the live session,
    /// pushing undo history, advancing `SessionEpoch`, and marking post-dry captures stale.
    pub fn apply_engine_state_snapshot(
        &mut self,
        mut state: pipeline::EngineStateSnapshot,
    ) -> Result<(), String> {
        if state.version != 1 {
            return Err(format!(
                "Unsupported engine state version {}",
                state.version
            ));
        }
        if !state.post_dry.preamp_drive.is_finite() {
            return Err("Engine state preamp_drive must be finite".to_owned());
        }
        if !state.voicing.profile_guidance_strength.is_finite()
            || state
                .voicing
                .noise_reduction_override
                .is_some_and(|v| !v.is_finite())
            || state
                .voicing
                .smooth_hf_override
                .is_some_and(|v| !v.is_finite())
        {
            return Err("Engine state voicing parameters must be finite".to_owned());
        }
        state
            .post_dry
            .plugin_slot
            .validate()
            .map_err(|e| format!("Invalid plugin slot in engine state: {e}"))?;
        state
            .post_dry
            .rig
            .validate(self.sources.len(), self.mics.len(), self.surfaces.len())
            .map_err(|e| format!("Invalid studio rig in engine state: {e}"))?;
        state.post_dry.rig.clamp_all();
        state.voicing.profile_guidance_strength =
            state.voicing.profile_guidance_strength.clamp(0.0, 1.0);

        self.history.push(self.snapshot());
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.latest_load_seq = self.allocate_request_seq();
        self.slider_gesture_origin = None;
        self.knot_gesture_origin = None;
        self.selected_source_idx = state
            .post_dry
            .rig
            .source_index
            .min(self.sources.len().saturating_sub(1));
        if self.book_prior_override_idx.is_none() {
            self.invalidate_cached_hdr_stems();
        }
        self.voicing = state.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = state.voicing;
        self.candidate_preview = None;
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
        self.mic_enabled = state.post_dry.mic_enabled;
        self.preamp_drive = state.post_dry.preamp_drive.clamp(0.0, 1.0);
        self.room_enabled = state.post_dry.room_enabled;
        self.rig = state.post_dry.rig;
        self.plugin_slot = state.post_dry.plugin_slot;
        if let Some(perf) = &self.performance {
            self.note_summaries =
                Arc::from(perf.summarize_notes_with_context(
                    &self.voicing,
                    self.render_instructions.as_deref(),
                ));
        }
        self.recompute_capture_staleness();
        self.recompute_vector_diagnostics();
        Ok(())
    }
}
