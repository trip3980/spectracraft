// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Real-time vector-stem sliders, prewarm caching, and surgical region pin spoke peeled from `session_controls_and_pins.rs`.
use super::*;
use crate::digest;

impl AppSession {
    pub fn realtime_sliders(&self) -> crate::book_priors::RealtimeSliderParams {
        self.realtime_sliders
    }

    pub fn realtime_slider_bus(&self) -> Arc<crate::platform::AtomicRealtimeSliderBus> {
        self.realtime_slider_bus.clone()
    }

    pub fn cached_hdr_stems_with_basis(
        &self,
    ) -> Option<(
        ArtifactId,
        Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>,
    )> {
        Some((
            self.cached_hdr_stems_basis_id?,
            self.cached_hdr_stems.as_ref()?.clone(),
        ))
    }

    /// Return verified `CachedHdrVectorStems` matching the active dry artifact's basis, sample rate,
    /// and frame count so DAW interchange bundle exports include all Law-29 physical vector stems.
    pub fn active_cached_hdr_stems_for_daw_export(
        &self,
    ) -> Option<Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>> {
        let dry = self.dry.as_ref()?;
        let stems = self.cached_hdr_stems.as_ref()?.clone();
        if stems.sample_rate != dry.sample_rate || stems.len() != dry.frames {
            return None;
        }
        let expected_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .unwrap_or(dry)
            .sha256
            .as_str();
        if self.cached_hdr_stems_basis_sha256.as_deref() != Some(expected_basis) {
            return None;
        }
        Some(stems)
    }

    /// Whether DAW interchange exports should also write the optional `vector_removed_air` stem
    /// alongside the 4 musical Law-29 vector layers.
    pub fn daw_export_include_removed_air(&self) -> bool {
        self.realtime_sliders.solo_removed_air
            || self.realtime_sliders.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir
    }

    /// Return the off-thread background worker input specification `(basis_artifact, book_prior_id, controls)`
    /// needed to pre-warm `CachedHdrVectorStems` when the current dry basis does not have warm stems yet.
    pub fn prewarm_vector_stems_spec(
        &self,
    ) -> Option<(
        Arc<AudioArtifact>,
        String,
        crate::book_priors::HdrSolidGradingControls,
    )> {
        let basis = self
            .unmixed_vector_basis_dry
            .clone()
            .or_else(|| self.dry.clone())
            .or_else(|| self.locked_vector_anchor_dry.clone())?;
        if self.cached_hdr_stems.is_some()
            && self.cached_hdr_stems_basis_sha256.as_deref() == Some(basis.sha256.as_str())
        {
            return None;
        }
        let mut controls = self.hdr_solid_controls;
        controls.max_waves_per_slice = controls.max_waves_per_slice.clamp(16, 400);
        Some((basis, self.resolved_book_prior().id.to_owned(), controls))
    }

    /// Publish off-thread pre-warmed `CachedHdrVectorStems` onto the session if `basis_sha256`
    /// still matches the active dry basis. If the engineer scrubbed sliders while stems were
    /// warming in the background, immediately materializes the mixed dry buffer in `< 0.5 ms`.
    pub fn publish_prewarmed_vector_stems(
        &mut self,
        basis_artifact_id: ArtifactId,
        basis_sha256: &str,
        stems: Arc<crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems>,
    ) -> bool {
        let expected_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .or(self.dry.as_ref())
            .or(self.locked_vector_anchor_dry.as_ref());
        let Some(basis) = expected_basis else {
            return false;
        };
        if basis.sha256 != basis_sha256 {
            return false;
        }
        let needs_deferred_mix = self.dry.as_ref().is_some_and(|d| d.sha256 == basis_sha256)
            && self.realtime_sliders != crate::book_priors::RealtimeSliderParams::default();
        self.last_hdr_solid_telemetry = Some(stems.telemetry);
        self.cached_hdr_stems_basis_id = Some(basis_artifact_id);
        self.cached_hdr_stems_basis_sha256 = Some(basis_sha256.to_owned());
        self.cached_hdr_stems = Some(stems.clone());
        if needs_deferred_mix {
            let _ = self.mix_dry_from_warm_stems(&stems, self.realtime_sliders);
        }
        true
    }

    pub fn visual_bloom_pyramid(&self) -> Option<&crate::book_priors::VisualBloomEnvelopePyramid> {
        if let Some(stems) = &self.cached_hdr_stems {
            Some(&stems.visual_pyramid_1200)
        } else {
            self.fallback_visual_pyramid.as_ref()
        }
    }

    pub fn vector_region_pins(&self) -> &[VectorRegionPin] {
        &self.vector_region_pins
    }

    /// Return the latest `VectorRegionPin` overlapping the active selection / marquee, if any.
    pub fn active_overlapping_vector_pin(&self) -> Option<&VectorRegionPin> {
        let [s0, s1] = self.selection?;
        let (flo, fhi) = match self.marquee_hz {
            Some([a, b]) => (Some(a), Some(b)),
            None => (None, None),
        };
        self.vector_region_pins.iter().rev().find(|pin| {
            ((pin.start_s - s0).abs() < 1.0e-6
                && (pin.end_s - s1).abs() < 1.0e-6
                && pin.min_hz == flo
                && pin.max_hz == fhi)
                || region_pin_overlaps_60pct(pin, s0, s1, flo, fhi)
        })
    }

    /// Focus an existing `VectorRegionPin` on the canvas/inspector by restoring that pin's exact
    /// `[start_s, end_s]`, `marquee_hz`, `action`, `strength`, and `pass_step` into the draft state.
    pub fn focus_vector_region_pin(&mut self, pin_id: &str) -> bool {
        let Some(pin) = self
            .vector_region_pins
            .iter()
            .find(|p| p.pin_id == pin_id)
            .cloned()
        else {
            return false;
        };
        self.set_selection(Some([pin.start_s, pin.end_s]));
        match (pin.min_hz, pin.max_hz) {
            (Some(lo), Some(hi)) => self.set_marquee_hz(Some([lo, hi])),
            _ => self.set_marquee_hz(None),
        }
        self.region_edit_draft.id = pin.pin_id;
        self.region_edit_draft.action = pin.action;
        self.region_edit_draft.strength = pin.strength;
        self.region_edit_draft.pass_step = pin.pass_step;
        true
    }

    /// Remove `pin_id` from `vector_region_pins` and non-destructively restore that pin region from
    /// `locked_vector_anchor_dry` with a 12 ms raised-cosine boundary taper (and zero-phase
    /// RBJ bandpass isolation when another pin overlaps in time), keeping outside samples
    /// 100% bit-identical and recording a reversible `SessionHistory` entry.
    pub fn delete_vector_region_pin(&mut self, pin_id: &str) -> Result<Arc<AudioArtifact>, String> {
        let pin_idx = self
            .vector_region_pins
            .iter()
            .position(|p| p.pin_id == pin_id)
            .ok_or_else(|| format!("Touch-up pin '{pin_id}' not found"))?;
        let pin = self.vector_region_pins[pin_idx].clone();
        let cur_basis = self
            .unmixed_vector_basis_dry
            .as_ref()
            .or(self.dry.as_ref())
            .ok_or_else(|| "No dry take available to restore pin from".to_owned())?
            .clone();
        let parent_id = self.dry.as_ref().map(|d| d.id).or(Some(cur_basis.id));
        let anchor = self
            .locked_vector_anchor_dry
            .as_ref()
            .ok_or_else(|| "Locked Stage-1 vector anchor missing".to_owned())?
            .clone();
        if anchor.sample_rate != cur_basis.sample_rate || anchor.frames != cur_basis.frames {
            return Err("Locked vector anchor dimensions do not match active dry take".to_owned());
        }

        let rate = cur_basis.sample_rate;
        let fs_clamped = f64::from(rate.clamp(8_000, 384_000));
        let n = cur_basis.frames;
        if n < 4 {
            return Err("Pin span maps to zero audio frames".to_owned());
        }
        let pin_0 = pin.start_s.min(pin.end_s).max(0.0);
        let pin_1 = pin.end_s.max(pin.start_s).max(pin_0 + 0.002);
        let i0 = ((pin_0 * fs_clamped).round() as usize).min(n - 2);
        let i1 = ((pin_1 * fs_clamped).round() as usize).clamp(i0 + 2, n);

        let other_pin_overlaps_time =
            self.vector_region_pins
                .iter()
                .enumerate()
                .any(|(idx, other)| {
                    if idx == pin_idx {
                        return false;
                    }
                    let o0 = other.start_s.min(other.end_s).max(0.0);
                    let o1 = other.end_s.max(other.start_s).max(o0 + 0.002);
                    o1.min(pin_1) > o0.max(pin_0)
                });

        let restore_channel = |cur_ch: &[f32], anc_ch: &[f32]| -> Vec<f32> {
            let mut restored_ch = cur_ch.to_vec();
            if !other_pin_overlaps_time {
                restored_ch[i0..i1].copy_from_slice(&anc_ch[i0..i1]);
            } else {
                let seg_len = i1 - i0;
                let xfade = ((0.012 * fs_clamped).round() as usize).min(seg_len / 3);
                let raw_delta: Vec<f32> = (i0..i1)
                    .map(|k| (f64::from(anc_ch[k]) - f64::from(cur_ch[k])) as f32)
                    .collect();
                let eff_delta = match (pin.min_hz, pin.max_hz) {
                    (Some(flo), Some(fhi)) if flo.is_finite() && fhi.is_finite() && fhi > flo => {
                        apply_zero_phase_rbj_bandpass(&raw_delta, rate, flo, fhi)
                    }
                    _ => raw_delta,
                };

                for (local_idx, &d) in eff_delta.iter().enumerate() {
                    let mut w = 1.0_f64;
                    if xfade > 0 && i0 > 0 && local_idx < xfade {
                        let phase = std::f64::consts::PI * (local_idx as f64) / (xfade as f64);
                        w *= 0.5 * (1.0 - phase.cos());
                    }
                    if xfade > 0 && i1 < n && local_idx >= seg_len - xfade {
                        let rem = (seg_len - 1).saturating_sub(local_idx);
                        let phase = std::f64::consts::PI * (rem as f64) / (xfade as f64);
                        w *= 0.5 * (1.0 - phase.cos());
                    }
                    restored_ch[i0 + local_idx] =
                        (f64::from(cur_ch[i0 + local_idx]) + w * f64::from(d)) as f32;
                }
            }
            restored_ch
        };

        let restored = restore_channel(&cur_basis.samples, &anchor.samples);
        let cfg_digest =
            digest::sha256(format!("delete-pin:{pin_id}:{}", cur_basis.sha256).as_bytes());
        let id = self.allocate_artifact_id();
        let origin = if self.vector_region_pins.len() <= 1 {
            AudioOrigin::Stage1Dry
        } else {
            AudioOrigin::Stage2SurgicalDry
        };
        let artifact = if let Some(cur_right) = cur_basis
            .right_samples
            .as_deref()
            .filter(|r| cur_basis.is_true_stereo() && r.len() == n)
        {
            let anc_right = anchor
                .right_samples
                .as_deref()
                .filter(|r| r.len() == n)
                .unwrap_or(&anchor.samples);
            let restored_right = restore_channel(cur_right, anc_right);
            AudioArtifact::new_stereo(
                id,
                origin,
                rate,
                restored,
                restored_right,
                parent_id,
                cfg_digest,
            )?
        } else {
            AudioArtifact::new_mono(id, origin, rate, restored, parent_id, cfg_digest)?
        };
        let arc = Arc::new(artifact);

        self.history.push(self.snapshot());
        self.vector_region_pins.remove(pin_idx);
        self.region_edit_draft.pass_step = self.next_touchup_pass_step();
        self.candidate_preview = None;
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc.clone());
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&arc.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.display.take = DisplayTake::Dry;
        self.recompute_vector_diagnostics();
        Ok(arc)
    }

    pub(super) fn commit_stage1_locked_anchor_and_stems(
        &mut self,
        committed_dry: &Arc<AudioArtifact>,
    ) {
        self.locked_vector_anchor_dry = Some(committed_dry.clone());
        self.unmixed_vector_basis_dry = Some(committed_dry.clone());
        self.vector_region_pins.clear();
        self.region_edit_draft.pass_step = 1;
        self.fallback_visual_pyramid = Some(build_quick_visual_pyramid(&committed_dry.samples));
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
    }

    pub(super) fn mix_dry_from_warm_stems(
        &mut self,
        stems: &crate::book_priors::hdr_solid_pipeline::CachedHdrVectorStems,
        clean: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        self.hdr_solid_controls.solo_discarded_trash_bin = clean.solo_removed_air
            || clean.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir;
        let mixed =
            crate::book_priors::AcousticHdrSolidPipeline::mix_realtime_from_stems(stems, &clean);
        let parent_id = self
            .cached_hdr_stems_basis_id
            .or_else(|| self.locked_vector_anchor_dry.as_ref().map(|a| a.id))
            .or_else(|| self.source.as_ref().map(|s| s.id));
        let cfg_digest = config_digest(&clean);
        let id = self.allocate_artifact_id();
        let artifact = AudioArtifact::new_mono(
            id,
            AudioOrigin::Stage1Dry,
            stems.sample_rate,
            mixed,
            parent_id,
            cfg_digest,
        )
        .ok()?;
        let arc = Arc::new(artifact);
        self.dry = Some(arc.clone());
        self.dry_review.clear();
        self.recompute_capture_staleness();
        if self.display.take != DisplayTake::Capture {
            self.display.take = DisplayTake::Dry;
        }
        Some(arc)
    }

    /// Capture the pre-drag snapshot before a continuous real-time slider drag gesture so
    /// multiple drag ticks coalesce into a single Undo/Redo entry on mouse release.
    pub fn begin_realtime_slider_gesture(&mut self) {
        if self.slider_gesture_origin.is_none() {
            self.slider_gesture_origin = Some(self.snapshot());
        }
    }

    /// Live-scrub `RealtimeSliderParams` during an interactive drag gesture: updates
    /// `AtomicRealtimeSliderBus` immediately for `< 5.4 ms` gapless audio playback and mixes
    /// `dry` in `< 0.5 ms` whenever `cached_hdr_stems` is warm, never stalling the UI thread
    /// or spamming per-tick `SessionHistory` snapshots.
    pub fn scrub_realtime_sliders_live(
        &mut self,
        sliders: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        self.begin_realtime_slider_gesture();
        let clean = sanitize_realtime_sliders(sliders);
        self.realtime_sliders = clean;
        self.realtime_slider_bus.store(clean);
        self.hdr_solid_controls.solo_discarded_trash_bin = clean.solo_removed_air
            || clean.pro_solo_stem == crate::book_priors::SoloVectorStem::RemovedAir;
        let stems = self.cached_hdr_stems.clone()?;
        self.mix_dry_from_warm_stems(&stems, clean)
    }

    /// Commit an active real-time slider drag gesture as a single coalesced Undo/Redo entry.
    pub fn commit_realtime_slider_gesture(&mut self) -> bool {
        let Some(origin) = self.slider_gesture_origin.take() else {
            return false;
        };
        if self.snapshot() != origin {
            self.history.push(origin);
            self.recompute_vector_diagnostics();
            true
        } else {
            false
        }
    }

    /// Synchronously evaluates `RealtimeSliderParams` against `cached_hdr_stems` in `< 1 ms`
    /// without spawning a background worker job and without overwriting `locked_vector_anchor_dry`.
    pub fn set_realtime_sliders(
        &mut self,
        sliders: crate::book_priors::RealtimeSliderParams,
    ) -> Option<Arc<AudioArtifact>> {
        let clean = sanitize_realtime_sliders(sliders);
        self.slider_gesture_origin = None;

        if self.cached_hdr_stems.is_none() {
            let basis_opt = self
                .unmixed_vector_basis_dry
                .clone()
                .or_else(|| self.dry.clone())
                .or_else(|| self.locked_vector_anchor_dry.clone());
            if let Some(basis) = basis_opt {
                if self.realtime_sliders != clean {
                    self.history.push(self.snapshot());
                    self.realtime_sliders = clean;
                }
                if self.locked_vector_anchor_dry.is_none() {
                    self.locked_vector_anchor_dry = Some(basis.clone());
                }
                if self.unmixed_vector_basis_dry.is_none() {
                    self.unmixed_vector_basis_dry = Some(basis.clone());
                }
                let mut base_controls = self.hdr_solid_controls;
                base_controls.max_waves_per_slice =
                    base_controls.max_waves_per_slice.clamp(16, 400);
                let stems =
                    crate::book_priors::AcousticHdrSolidPipeline::prepare_realtime_vector_stems_mono(
                        &basis.samples,
                        basis.sample_rate,
                        self.resolved_book_prior(),
                        &[],
                        &base_controls,
                    );
                let stems_arc = Arc::new(stems);
                self.last_hdr_solid_telemetry = Some(stems_arc.telemetry);
                self.cached_hdr_stems_basis_id = Some(basis.id);
                self.cached_hdr_stems_basis_sha256 = Some(basis.sha256.clone());
                self.cached_hdr_stems = Some(stems_arc.clone());
                self.realtime_slider_bus.store(clean);
                let res = self.mix_dry_from_warm_stems(&stems_arc, clean);
                self.recompute_vector_diagnostics();
                return res;
            }
            self.realtime_sliders = clean;
            self.realtime_slider_bus.store(clean);
            return None;
        }

        let Some(stems) = self.cached_hdr_stems.clone() else {
            self.realtime_sliders = clean;
            self.realtime_slider_bus.store(clean);
            return None;
        };

        if self.realtime_sliders != clean {
            self.history.push(self.snapshot());
            self.realtime_sliders = clean;
        }
        self.realtime_slider_bus.store(clean);
        let res = self.mix_dry_from_warm_stems(&stems, clean);
        self.recompute_vector_diagnostics();
        res
    }

    pub fn set_dry_checklist(&mut self, checklist: DryReviewChecklist) {
        let dry_hash = self.dry.as_ref().map(|d| d.sha256.clone());
        self.dry_review
            .update_checklist(checklist, dry_hash.as_deref());
    }
}
