// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Async Stage 1-5 dry, note/chord patch, candidate preview, and region edit job spoke.
use super::*;

impl AppSession {
    // ---------- Async job request & validated publication boundary ----------

    /// Prepare a Stage 1 dry regeneration job bound to the active source and session epoch.
    /// Automatically reuses the existing immutable `Performance` evidence when only rendering
    /// settings (e.g. `voicing`) changed and the source excerpt & analyzer capability match (`SC-LIB-005`).
    pub fn begin_dry_request(&mut self) -> Result<DryJobSpec, String> {
        self.begin_dry_request_inner(false)
    }

    /// Prepare a Stage 1 dry regeneration job forcing fresh cue extraction from the loaded source.
    pub fn begin_dry_request_force_reanalyze(&mut self) -> Result<DryJobSpec, String> {
        self.begin_dry_request_inner(true)
    }

    /// Number of detected notes in the active source-free `Performance` packet.
    pub fn note_count(&self) -> usize {
        self.performance.as_ref().map_or(0, |p| p.notes().len())
    }

    /// Step the selected Stage 1 note index across detected `Performance` notes.
    pub fn step_selected_note(&mut self, delta: isize) {
        let count = self.note_count();
        if count == 0 {
            self.selected_note_idx = 0;
            return;
        }
        let span = count as isize;
        let cur = (self.selected_note_idx % count) as isize;
        self.selected_note_idx = (cur + delta.rem_euclid(span)).rem_euclid(span) as usize;
    }

    /// Return the cached canonical summary for the currently selected Stage 1 note cue in O(1) (`A13`).
    pub fn selected_note_summary(&self) -> Option<reperform::NoteSummaryReport> {
        if self.display.take == DisplayTake::CandidatePreview {
            if let Some(cand) = &self.candidate_preview {
                if !cand.note_summaries.is_empty() {
                    let idx = self.selected_note_idx.min(cand.note_summaries.len() - 1);
                    return cand.note_summaries.get(idx).cloned();
                }
            }
        }
        if self.note_summaries.is_empty() {
            let perf = self.performance.as_ref()?;
            let summaries = perf
                .summarize_notes_with_context(&self.voicing, self.render_instructions.as_deref());
            if summaries.is_empty() {
                return None;
            }
            let idx = self.selected_note_idx.min(summaries.len() - 1);
            return summaries.into_iter().nth(idx);
        }
        let idx = self.selected_note_idx.min(self.note_summaries.len() - 1);
        self.note_summaries.get(idx).cloned()
    }

    /// Return all cached note summaries for the active take (or candidate preview when viewing CandidatePreview).
    pub fn active_note_summaries(&self) -> &[reperform::NoteSummaryReport] {
        if self.display.take == DisplayTake::CandidatePreview {
            if let Some(cand) = &self.candidate_preview {
                return &cand.note_summaries;
            }
        }
        &self.note_summaries
    }

    /// Record a Stage 1 `NoteEditPatch` (`level_scale` / additive `re_picks` / `pitch_offset_cents` /
    /// `target_midi` / `target_hz` / `pitch_center_blend`) in a new `DryRenderInstructions` overlay
    /// without mutating `Performance` evidence (`A03`), and return a `DryJobSpec` that re-synthesizes
    /// Stage 1 dry audio off-thread with zero original PCM opened.
    pub(super) fn ensure_supported_single_source_profile(&self) -> Result<SourceEntry, String> {
        let source_entry = self.current_source_entry().clone();
        if reperform::source_analysis_capability(&source_entry)
            == reperform::SourceAnalysisCapability::Unsupported
        {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source_entry.name, source_entry.id
            ));
        }
        Ok(source_entry)
    }

    pub fn begin_note_patch_dry_request(
        &mut self,
        patch: reperform::NoteEditPatch,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before editing Stage 1 note cues".to_owned())?;
        let perf = self
            .performance
            .clone()
            .ok_or_else(|| "Regenerate Stage 1 dry audio before editing note cues".to_owned())?;
        let source_entry = self.ensure_supported_single_source_profile()?;
        if perf.notes().is_empty() {
            return Err("No discrete pitched note cues detected in active dry take".to_owned());
        }

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Failed to compute evidence digest: {e}"))?,
        };
        let mut next_instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));
        next_instr
            .upsert_patch(&perf, patch)
            .map_err(|e| format!("Note cue patch rejected: {e}"))?;

        let instr_opt = if next_instr.is_empty() {
            None
        } else {
            Some(Arc::new(next_instr))
        };

        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(instr_opt.as_deref()),
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry,
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: instr_opt,
        })
    }

    /// Apply a coordinated simultaneous chord edit transaction across verified chord-member notes
    /// without mutating immutable `Performance` evidence (`A03`).
    pub fn begin_chord_patch_dry_request(
        &mut self,
        patches: Vec<reperform::NoteEditPatch>,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before editing chord cues".to_owned())?;
        let perf = self
            .performance
            .clone()
            .ok_or_else(|| "Regenerate Stage 1 dry audio before editing chord cues".to_owned())?;
        let _ = self.ensure_supported_single_source_profile()?;
        if perf.notes().is_empty() {
            return Err("No discrete pitched note cues detected in active dry take".to_owned());
        }
        if patches.is_empty() {
            return Err("Chord patch list cannot be empty".to_owned());
        }
        let anchor_idx = patches[0].index;
        if anchor_idx >= perf.notes().len() {
            return Err(format!(
                "Chord note index {anchor_idx} out of bounds for {} detected notes",
                perf.notes().len()
            ));
        }
        let allowed_members = perf.overlapping_chord_notes(anchor_idx);
        for p in &patches {
            if p.index >= perf.notes().len() {
                return Err(format!(
                    "Chord member note index {} out of bounds for {} detected notes",
                    p.index,
                    perf.notes().len()
                ));
            }
            if !allowed_members.contains(&p.index) {
                return Err(format!(
                    "Note {} is not a verified simultaneous chord member of anchor note {anchor_idx}",
                    p.index
                ));
            }
        }

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Failed to compute evidence digest: {e}"))?,
        };
        let mut next_instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));

        for patch in patches {
            next_instr
                .upsert_patch(&perf, patch)
                .map_err(|e| format!("Chord member patch rejected: {e}"))?;
        }

        let instr_opt = if next_instr.is_empty() {
            None
        } else {
            Some(Arc::new(next_instr))
        };
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(instr_opt.as_deref()),
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: instr_opt,
        })
    }

    /// Number of notes with active derived `DryRenderInstructions` refinements.
    pub fn active_refinement_count(&self) -> usize {
        self.render_instructions
            .as_ref()
            .map_or(0, |instr| instr.note_patches.len())
    }

    /// Short 12-hex-char SHA-256 of active derived `DryRenderInstructions`, or `None` when pure Stage 1.
    pub fn render_instructions_sha256_short(&self) -> Option<String> {
        let instr = self
            .render_instructions
            .as_ref()
            .filter(|i| !i.is_empty())?;
        instr
            .instructions_sha256()
            .ok()
            .map(|s| s.chars().take(12).collect())
    }

    /// Remove any manual refinement patch on `note_index` without mutating immutable `Performance`
    /// evidence (`A03`), returning a `DryJobSpec` that re-renders dry audio cleanly.
    pub fn begin_reset_note_patch_dry_request(
        &mut self,
        note_index: usize,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before resetting note refinements".to_owned())?;
        let perf = self.performance.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before resetting note refinements".to_owned()
        })?;
        let _ = self.ensure_supported_single_source_profile()?;
        if note_index >= perf.notes().len() {
            return Err(format!(
                "Note index {note_index} out of bounds for {} detected notes",
                perf.notes().len()
            ));
        }
        let mut next_instr = match self.render_instructions.as_deref().cloned() {
            Some(instr) => instr,
            None => return Err("No manual note refinements are active".to_owned()),
        };
        if !next_instr.remove_patch(note_index) {
            return Err(format!(
                "Note {} has no manual refinement to reset",
                note_index + 1
            ));
        }
        let instr_opt = if next_instr.is_empty() {
            None
        } else {
            Some(Arc::new(next_instr))
        };
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(instr_opt.as_deref()),
        };
        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: instr_opt,
        })
    }

    /// Clear all manual `DryRenderInstructions` patches and re-synthesize pure unrefined Stage 1 dry
    /// audio from immutable `Performance` evidence (`A03`).
    pub fn begin_reset_all_refinements_dry_request(&mut self) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before resetting refinements".to_owned())?;
        let perf = self.performance.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before resetting refinements".to_owned()
        })?;
        let _ = self.ensure_supported_single_source_profile()?;
        if self
            .render_instructions
            .as_ref()
            .is_none_or(|i| i.is_empty())
        {
            return Err("No manual note refinements are active".to_owned());
        }
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;
        let excerpt_span = self.dry_excerpt_span.unwrap_or([0, source.frames.max(1)]);
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(None),
        };
        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            existing_evidence: Some(perf),
            render_instructions: None,
        })
    }

    pub(super) fn begin_dry_request_inner(
        &mut self,
        force_reanalyze: bool,
    ) -> Result<DryJobSpec, String> {
        let source = self
            .source
            .clone()
            .ok_or_else(|| "Import a WAV file before regenerating Stage 1 dry audio".to_owned())?;
        let seq = self.allocate_request_seq();
        self.latest_dry_seq = seq;

        let max_frames = (f64::from(source.sample_rate) * MAX_REGEN_SECONDS).round() as usize;
        let end = source.frames.min(max_frames.max(1));
        let excerpt_span = [0, end];
        let source_entry = self.current_source_entry().clone();
        let needed_cap = reperform::source_analysis_capability(&source_entry);
        if needed_cap == reperform::SourceAnalysisCapability::Unsupported {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source_entry.name, source_entry.id
            ));
        }

        let (existing_evidence, render_instructions) = if !force_reanalyze
            && self.evidence_capability == Some(needed_cap)
            && self.dry_excerpt_span == Some(excerpt_span)
        {
            (self.performance.clone(), self.render_instructions.clone())
        } else {
            (None, None)
        };

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: self.dry_config_digest_for(render_instructions.as_deref()),
        };

        let (coherent_mono, fresh_scan) = build_coherent_stage1_analysis_mono(&source);
        self.fault_scan = fresh_scan;
        Ok(DryJobSpec {
            guard,
            source_samples: coherent_mono,
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry,
            voicing: self.voicing.clone(),
            existing_evidence,
            render_instructions,
        })
    }

    /// Validate guard and publish Stage 1 dry audio (without separate render instructions).
    pub fn publish_dry_result(
        &mut self,
        guard: &CompletionGuard,
        performance: Performance,
        samples: Vec<f32>,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        self.publish_dry_result_with_instructions(guard, performance, None, samples)
    }

    /// Validate guard and publish Stage 1 dry audio along with optional `DryRenderInstructions` (`A03`, `A13`).
    pub fn publish_dry_result_with_instructions(
        &mut self,
        guard: &CompletionGuard,
        performance: Performance,
        render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
        samples: Vec<f32>,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        let clean_instr = render_instructions.filter(|i| !i.is_empty());
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_dry_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_dry_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.source.as_ref().map(|s| s.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let cur_cfg = self.dry_config_digest_for(clean_instr.as_deref());
        if guard.config_digest != cur_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: cur_cfg,
                got: guard.config_digest.clone(),
            });
        }

        performance
            .validate_source_free_packet()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        let ev_sha = performance
            .evidence_sha256()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        if let Some(instr) = clean_instr.as_deref() {
            instr
                .validate_for(&performance, Some(&ev_sha))
                .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        }

        let id = self.allocate_artifact_id();
        let stereo_pair = self.source.as_deref().and_then(|src| {
            project_stage1_dry_stereo_channels(
                &samples,
                src,
                &self.fault_scan,
                f64::from(self.expressive_dials.stereo_stage_width),
            )
        });
        let artifact = match stereo_pair {
            Some((st_l, st_r)) => AudioArtifact::new_stereo(
                id,
                AudioOrigin::Stage1Dry,
                performance.rate(),
                st_l,
                st_r,
                expected_parent,
                guard.config_digest.clone(),
            ),
            None => AudioArtifact::new_mono(
                id,
                AudioOrigin::Stage1Dry,
                performance.rate(),
                samples,
                expected_parent,
                guard.config_digest.clone(),
            ),
        }
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);
        let summaries: Arc<[reperform::NoteSummaryReport]> = Arc::from(
            performance.summarize_notes_with_context(&self.voicing, clean_instr.as_deref()),
        );

        self.history.push(self.snapshot());
        self.performance = Some(Arc::new(performance));
        self.render_instructions = clean_instr;
        self.note_summaries = summaries;
        self.evidence_sha256 = Some(ev_sha);
        self.evidence_capability = Some(reperform::source_analysis_capability(
            self.current_source_entry(),
        ));
        let prev_start = self.dry_excerpt_span.map(|[s0, _]| s0).unwrap_or(0);
        let max_end = self
            .source
            .as_ref()
            .map(|s| s.frames)
            .unwrap_or(prev_start.saturating_add(arc.frames));
        let start = if prev_start.saturating_add(arc.frames) <= max_end {
            prev_start
        } else {
            0
        };
        self.dry_excerpt_span = Some([start, start.saturating_add(arc.frames)]);
        self.dry_producing_config = Some(DryProducingConfig {
            source_idx: self.selected_source_idx,
            source_id: self.current_source_entry().id.clone(),
            voicing: self.voicing.clone(),
            config_digest: guard.config_digest.clone(),
        });
        self.reconstruct_draft_seed = self.committed_seed();
        self.reconstruct_draft_voicing = self.voicing.clone();
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.commit_stage1_locked_anchor_and_stems(&arc);
        self.last_region_edit = None;
        // Revision-bound approval: new dry revision invalidates prior checklist approval.
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    /// Prepare an uncommitted transactional Stage 1 candidate preview job using
    /// `reconstruct_draft_voicing` without mutating `session.voicing`, `session.dry`,
    /// `session.dry_review`, or `SessionHistory`.
    pub fn begin_candidate_preview_request(&mut self) -> Result<DryJobSpec, String> {
        let source = self.source.clone().ok_or_else(|| {
            "Import a WAV file before previewing Stage 1 reconstruction".to_owned()
        })?;
        let seq = self.allocate_request_seq();
        self.latest_preview_seq = seq;

        let max_frames = (f64::from(source.sample_rate) * MAX_REGEN_SECONDS).round() as usize;
        let end = source.frames.min(max_frames.max(1));
        let excerpt_span = [0, end];
        let source_entry = self.current_source_entry().clone();
        let needed_cap = reperform::source_analysis_capability(&source_entry);
        if needed_cap == reperform::SourceAnalysisCapability::Unsupported {
            return Err(format!(
                "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
                source_entry.name, source_entry.id
            ));
        }

        let perf_has_analyzed_evidence = |perf: &Performance| {
            !perf.notes.is_empty() || !perf.frame_evidence.is_empty() || perf.voice_track.is_some()
        };
        let (existing_evidence, render_instructions) = if self.evidence_capability
            == Some(needed_cap)
            && self.dry_excerpt_span == Some(excerpt_span)
            && self
                .performance
                .as_deref()
                .is_some_and(perf_has_analyzed_evidence)
        {
            (self.performance.clone(), self.render_instructions.clone())
        } else if let Some(cand) = &self.candidate_preview {
            if perf_has_analyzed_evidence(&cand.performance)
                && cand.evidence_capability == needed_cap
                && cand.excerpt_span == excerpt_span
            {
                (Some(cand.performance.clone()), None)
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        let cfg_digest = Self::dry_config_digest_parts(
            &source_entry.id,
            &self.reconstruct_draft_voicing,
            render_instructions.as_deref(),
        );
        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(source.id),
            config_digest: cfg_digest,
        };

        Ok(DryJobSpec {
            guard,
            source_samples: source.samples.clone(),
            sample_rate: source.sample_rate,
            excerpt_span,
            source_entry,
            voicing: self.reconstruct_draft_voicing.clone(),
            existing_evidence,
            render_instructions,
        })
    }

    /// Publish an uncommitted candidate dry preview onto `self.candidate_preview` and switch
    /// display/auditioning to `DisplayTake::CandidatePreview` without mutating `self.dry`,
    /// `self.voicing`, `self.dry_review`, or `self.history`.
    pub fn publish_candidate_preview_result(
        &mut self,
        guard: &CompletionGuard,
        performance: Performance,
        render_instructions: Option<Arc<reperform::DryRenderInstructions>>,
        samples: Vec<f32>,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        let clean_instr = render_instructions.filter(|i| !i.is_empty());
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_preview_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_preview_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.source.as_ref().map(|s| s.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let expected_cfg = Self::dry_config_digest_parts(
            &self.current_source_entry().id,
            &self.reconstruct_draft_voicing,
            clean_instr.as_deref(),
        );
        if guard.config_digest != expected_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: expected_cfg,
                got: guard.config_digest.clone(),
            });
        }

        performance
            .validate_source_free_packet()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        let ev_sha = performance
            .evidence_sha256()
            .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        if let Some(instr) = clean_instr.as_deref() {
            instr
                .validate_for(&performance, Some(&ev_sha))
                .map_err(|e| StaleCompletionError::InvalidArtifact(e.to_string()))?;
        }

        let id = self.allocate_artifact_id();
        let stereo_pair = self.source.as_deref().and_then(|src| {
            project_stage1_dry_stereo_channels(
                &samples,
                src,
                &self.fault_scan,
                f64::from(self.expressive_dials.stereo_stage_width),
            )
        });
        let artifact = match stereo_pair {
            Some((st_l, st_r)) => AudioArtifact::new_stereo(
                id,
                AudioOrigin::Stage1Dry,
                performance.rate(),
                st_l,
                st_r,
                expected_parent,
                guard.config_digest.clone(),
            ),
            None => AudioArtifact::new_mono(
                id,
                AudioOrigin::Stage1Dry,
                performance.rate(),
                samples,
                expected_parent,
                guard.config_digest.clone(),
            ),
        }
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);
        let summaries: Arc<[reperform::NoteSummaryReport]> =
            Arc::from(performance.summarize_notes_with_context(
                &self.reconstruct_draft_voicing,
                clean_instr.as_deref(),
            ));
        let cap = reperform::source_analysis_capability(self.current_source_entry());
        let excerpt_span = [0, arc.frames];

        self.candidate_preview = Some(CandidateDryPreview {
            artifact: arc.clone(),
            performance: Arc::new(performance),
            evidence_sha256: ev_sha,
            evidence_capability: cap,
            excerpt_span,
            source_idx: self.selected_source_idx,
            source_id: self.current_source_entry().id.clone(),
            voicing: self.reconstruct_draft_voicing.clone(),
            render_instructions: clean_instr,
            note_summaries: summaries,
            config_digest: guard.config_digest.clone(),
        });
        self.display.take = DisplayTake::CandidatePreview;
        Ok(arc)
    }

    /// Stage an Equal-Depth 24-bit studio re-record preview (`Law 49`) onto `self.candidate_preview`
    /// so `DisplayTake::CandidatePreview` auditions Take 2 sample-accurately without mutating `self.dry`.
    pub fn stage_equal_depth_candidate_preview(
        &mut self,
        artifact: AudioArtifact,
    ) -> Arc<AudioArtifact> {
        let frames = artifact.frames;
        let sample_rate = artifact.sample_rate;
        let config_digest = artifact.config_digest.clone();
        let arc = Arc::new(artifact);
        let perf = match &self.performance {
            Some(existing) => existing.clone(),
            None => Arc::new(Performance {
                rate: sample_rate,
                samples: frames.min((sample_rate as usize).saturating_mul(90)).max(1),
                hop_s: 0.004,
                notes: Vec::new(),
                frame_evidence: Vec::new(),
                voice_track: None,
                analysis_capability: None,
            }),
        };
        let ev_sha = self
            .evidence_sha256
            .clone()
            .or_else(|| perf.evidence_sha256().ok())
            .unwrap_or_default();
        let clean_instr = self.render_instructions.clone().filter(|i| !i.is_empty());
        let summaries: Arc<[reperform::NoteSummaryReport]> =
            Arc::from(perf.summarize_notes_with_context(
                &self.reconstruct_draft_voicing,
                clean_instr.as_deref(),
            ));
        let cap = reperform::source_analysis_capability(self.current_source_entry());
        self.candidate_preview = Some(CandidateDryPreview {
            artifact: arc.clone(),
            performance: perf,
            evidence_sha256: ev_sha,
            evidence_capability: cap,
            excerpt_span: [0, frames],
            source_idx: self.selected_source_idx,
            source_id: self.current_source_entry().id.clone(),
            voicing: self.reconstruct_draft_voicing.clone(),
            render_instructions: clean_instr,
            note_summaries: summaries,
            config_digest,
        });
        arc
    }

    /// Commit `self.candidate_preview` atomically into `self.dry`, pushing `SessionHistory`
    /// and updating `self.voicing` while invalidating stale dry approval.
    pub fn apply_candidate_preview(&mut self) -> Result<Arc<AudioArtifact>, String> {
        let cand = self
            .candidate_preview
            .take()
            .ok_or_else(|| "No uncommitted candidate preview available to apply".to_owned())?;
        self.history.push(self.snapshot());
        self.selected_source_idx = cand.source_idx.min(self.sources.len().saturating_sub(1));
        self.rig.source_index = self.selected_source_idx;
        self.voicing = cand.voicing.clone();
        self.reconstruct_draft_voicing = cand.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        self.performance = Some(cand.performance);
        self.render_instructions = cand.render_instructions;
        self.note_summaries = cand.note_summaries;
        self.evidence_sha256 = Some(cand.evidence_sha256);
        self.evidence_capability = Some(cand.evidence_capability);
        self.dry_excerpt_span = Some(cand.excerpt_span);
        self.dry_producing_config = Some(DryProducingConfig {
            source_idx: self.selected_source_idx,
            source_id: cand.source_id,
            voicing: cand.voicing,
            config_digest: cand.config_digest,
        });
        let committed = cand.artifact;
        self.dry = Some(committed.clone());
        self.commit_stage1_locked_anchor_and_stems(&committed);
        self.last_region_edit = None;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(committed)
    }

    /// Discard any uncommitted `candidate_preview` and revert `reconstruct_draft_voicing` to
    /// committed `self.voicing` without mutating `self.dry`, `self.dry_review`, or `self.history`.
    pub fn cancel_candidate_preview(&mut self) {
        self.latest_preview_seq = self.allocate_request_seq();
        self.candidate_preview = None;
        self.reconstruct_draft_voicing = self.voicing.clone();
        self.reconstruct_draft_seed = self.committed_seed();
        if self.display.take == DisplayTake::CandidatePreview {
            self.display.take = if self.dry.is_some() {
                DisplayTake::Dry
            } else {
                DisplayTake::Original
            };
        }
    }

    /// Prepare a Stage 2 surgical region edit job. Strictly requires cached Stage 1/2 dry audio.
    pub fn begin_region_edit_request(&mut self) -> Result<RegionEditJobSpec, String> {
        let display_dry = self.dry.clone().ok_or_else(|| {
            "Regenerate Stage 1 dry audio before applying Stage 2 edits".to_owned()
        })?;
        let basis_dry = self
            .unmixed_vector_basis_dry
            .clone()
            .filter(|b| b.sample_rate == display_dry.sample_rate && b.frames == display_dry.frames)
            .unwrap_or_else(|| display_dry.clone());
        let perf = self
            .performance
            .clone()
            .ok_or_else(|| "Performance cues missing for Stage 2 region edit".to_owned())?;
        let perf_for_delta = if let Some(instr) = self
            .render_instructions
            .as_deref()
            .filter(|i| !i.is_empty())
        {
            let mut derived = (*perf).clone();
            derived
                .apply_note_patches(&instr.note_patches)
                .map_err(|e| format!("Active render instructions invalid for Stage 2 edit: {e}"))?;
            Arc::new(derived)
        } else {
            perf
        };
        let (edit, _matched_pin_idx) = self.resolved_region_edit_for_request();
        if edit.end_s <= edit.start_s {
            return Err(
                "Select a valid region (end_s > start_s) before applying Stage 2 edit".to_owned(),
            );
        }

        let eff_action = crate::region_edit::resolve_effective_action(edit.action, &edit.note)
            .unwrap_or(edit.action);
        let anchor_dry_samples = eff_action.is_anchor_locked_touchup().then(|| {
            self.locked_vector_anchor_dry
                .as_ref()
                .unwrap_or(&basis_dry)
                .samples
                .clone()
        });

        let seq = self.allocate_request_seq();
        self.latest_region_seq = seq;

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(display_dry.id),
            config_digest: self.region_edit_config_digest(&edit),
        };

        Ok(RegionEditJobSpec {
            guard,
            dry_samples: basis_dry.samples.clone(),
            anchor_dry_samples,
            performance: perf_for_delta,
            source_entry: self.current_source_entry().clone(),
            voicing: self.voicing.clone(),
            edit,
        })
    }

    /// Validate guard and publish Stage 2 surgical region edit onto the dry take.
    pub fn publish_region_edit_result(
        &mut self,
        guard: &CompletionGuard,
        output: RegionEditOutput,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_region_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_region_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.dry.as_ref().map(|d| d.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let (resolved_edit, matched_pin_idx) = self.resolved_region_edit_for_request();
        let cur_cfg = self.region_edit_config_digest(&resolved_edit);
        if guard.config_digest != cur_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: cur_cfg,
                got: guard.config_digest.clone(),
            });
        }
        if !output.outside_bit_identical {
            return Err(StaleCompletionError::InvalidArtifact(
                "Stage 2 invariant violation: samples outside edit region were modified".to_owned(),
            ));
        }

        let prior_dry = self.dry.clone().ok_or_else(|| {
            StaleCompletionError::InvalidArtifact("Dry buffer missing".to_owned())
        })?;
        let rate = prior_dry.sample_rate;
        let id = self.allocate_artifact_id();
        let artifact = if prior_dry.is_true_stereo() {
            let feather = ((0.008 * f64::from(rate)).round() as usize).clamp(4, 1024);
            let (next_l, next_r) = apply_channel_targeted_splice(
                &prior_dry.samples,
                prior_dry.right_samples.as_ref(),
                &output.edited_dry,
                None,
                self.channel_domain,
                self.channel_edit_target,
                output.start_sample,
                output.end_sample.max(output.start_sample + 1),
                feather,
            );
            AudioArtifact::new_planar_arcs(
                id,
                AudioOrigin::Stage2SurgicalDry,
                rate,
                next_l,
                next_r,
                expected_parent,
                guard.config_digest.clone(),
            )
        } else {
            AudioArtifact::new_mono(
                id,
                AudioOrigin::Stage2SurgicalDry,
                rate,
                output.edited_dry,
                expected_parent,
                guard.config_digest.clone(),
            )
        }
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);

        self.history.push(self.snapshot());
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc.clone());
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&arc.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        if output.effective_action.is_anchor_locked_touchup() {
            self.region_edit_draft.pass_step = resolved_edit.pass_step;
            let pin = VectorRegionPin {
                pin_id: resolved_edit.id,
                start_s: resolved_edit.start_s,
                end_s: resolved_edit.end_s,
                min_hz: resolved_edit.min_hz,
                max_hz: resolved_edit.max_hz,
                action: output.effective_action,
                pass_step: resolved_edit.pass_step,
                strength: resolved_edit.strength,
            };
            if let Some(idx) = matched_pin_idx {
                if let Some(slot) = self.vector_region_pins.get_mut(idx) {
                    *slot = pin;
                }
            } else {
                self.vector_region_pins.push(pin);
            }
        }
        self.last_region_edit = Some(RegionEditSummary {
            start_sample: output.start_sample,
            end_sample: output.end_sample,
            affected_notes: output.affected_notes,
            effective_action: output.effective_action,
            unresolved_note: output.unresolved_note,
            outside_bit_identical: output.outside_bit_identical,
        });
        // Revision-bound approval: edited dry audio requires fresh human review.
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    /// Prepare a Stages 3-5 post-dry capture job strictly from the current cached dry take.
    pub fn begin_post_dry_request(&mut self) -> Result<PostDryJobSpec, String> {
        let dry = self
            .dry
            .clone()
            .ok_or_else(|| "Regenerate Stage 1 dry audio before running Stages 3-5".to_owned())?;
        let cfg = self.post_dry_config();
        let cfg_hash = self.post_dry_config_digest();
        let seq = self.allocate_request_seq();
        self.latest_post_dry_seq = seq;

        let guard = CompletionGuard {
            session_id: self.session_id,
            epoch: self.epoch,
            request_seq: seq,
            expected_parent_id: Some(dry.id),
            config_digest: cfg_hash,
        };

        let hdr_solid = self.hdr_solid_enabled.then(|| {
            (
                self.resolved_book_prior().id.to_owned(),
                self.hdr_solid_controls,
            )
        });

        Ok(PostDryJobSpec {
            guard,
            dry_samples: dry.samples.clone(),
            sample_rate: dry.sample_rate,
            config: cfg,
            sources: self.sources.clone(),
            mics: self.mics.clone(),
            surfaces: self.surfaces.clone(),
            hdr_solid,
        })
    }

    /// Validate guard and publish Stages 3-5 post-dry capture result.
    pub fn publish_post_dry_result(
        &mut self,
        guard: &CompletionGuard,
        output: PipelineRenderOutput,
    ) -> Result<Arc<AudioArtifact>, StaleCompletionError> {
        if guard.session_id != self.session_id {
            return Err(StaleCompletionError::SessionMismatch {
                expected: self.session_id,
                got: guard.session_id,
            });
        }
        if guard.epoch != self.epoch {
            return Err(StaleCompletionError::EpochMismatch {
                expected: self.epoch,
                got: guard.epoch,
            });
        }
        if guard.request_seq < self.latest_post_dry_seq {
            return Err(StaleCompletionError::SupersededRequest {
                latest: self.latest_post_dry_seq,
                got: guard.request_seq,
            });
        }
        let expected_parent = self.dry.as_ref().map(|d| d.id);
        if guard.expected_parent_id != expected_parent {
            return Err(StaleCompletionError::ParentMismatch {
                expected: expected_parent,
                got: guard.expected_parent_id,
            });
        }
        let cur_cfg = self.post_dry_config_digest();
        if guard.config_digest != cur_cfg {
            return Err(StaleCompletionError::ConfigChanged {
                expected: cur_cfg,
                got: guard.config_digest.clone(),
            });
        }
        if output.summary.original_audio_opened {
            return Err(StaleCompletionError::InvalidArtifact(
                "Source-free invariant violation: original audio was opened in Stages 3-5"
                    .to_owned(),
            ));
        }

        let rate = self.dry.as_ref().map(|d| d.sample_rate).ok_or_else(|| {
            StaleCompletionError::InvalidArtifact("Dry buffer missing".to_owned())
        })?;
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::PostDryCapture,
            rate,
            output.samples,
            expected_parent,
            guard.config_digest.clone(),
        )
        .map_err(StaleCompletionError::InvalidArtifact)?;
        let arc = Arc::new(artifact);

        self.capture = Some(arc.clone());
        self.capture_producing_config = Some(self.post_dry_config());
        self.capture_summary = Some(output.summary);
        self.last_hdr_solid_telemetry = output.hdr_telemetry;
        self.capture_stale = false;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }
}
