// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Book-prior resolution, HDR solid controls, Bezier pitch curves, and dry digest spoke.
use super::*;

impl AppSession {
    pub fn post_dry_config(&self) -> PostDryPipelineConfig {
        let mut rig = self.rig.clone();
        rig.source_index = self.selected_source_idx;
        PostDryPipelineConfig {
            mic_enabled: self.mic_enabled,
            preamp_drive: self.preamp_drive.clamp(0.0, 1.0),
            room_enabled: self.room_enabled,
            rig,
            plugin_slot: self.plugin_slot.clone(),
        }
    }

    pub(super) fn post_dry_config_digest_parts(
        cfg: &PostDryPipelineConfig,
        hdr_solid: Option<(&str, &crate::book_priors::HdrSolidGradingControls)>,
    ) -> String {
        let mut eff = cfg.clone();
        if !eff.mic_enabled {
            eff.preamp_drive = 0.0;
        }
        if !eff.mic_enabled && !eff.room_enabled {
            eff.rig = StudioRig::sm7b_foam_reference();
        }
        if !eff.plugin_slot.enabled || eff.plugin_slot.plugin_id == pipeline::PluginId::None {
            eff.plugin_slot = PluginSlotConfig::default();
        }
        if let Some((prior_id, hdr_controls)) = hdr_solid {
            #[derive(Serialize)]
            struct PostDryWithHdr<'a> {
                post_dry: &'a PostDryPipelineConfig,
                prior_id: &'a str,
                hdr_controls: &'a crate::book_priors::HdrSolidGradingControls,
            }
            config_digest(&PostDryWithHdr {
                post_dry: &eff,
                prior_id,
                hdr_controls,
            })
        } else {
            config_digest(&eff)
        }
    }

    /// Effective post-dry configuration digest ignoring parameters of currently bypassed stages
    /// (Audit R21: changing bypassed preamp drive or room params does not mark capture stale).
    pub fn post_dry_config_digest(&self) -> String {
        let cfg = self.post_dry_config();
        let hdr = self
            .hdr_solid_enabled
            .then(|| (self.resolved_book_prior().id, &self.hdr_solid_controls));
        Self::post_dry_config_digest_parts(&cfg, hdr)
    }

    /// Ordered list of all 9 physical families in `vx_instruments::book_priors::CATALOG_204`.
    pub const BOOK_PRIOR_FAMILIES: [crate::book_priors::InstrumentFamily; 9] = [
        crate::book_priors::InstrumentFamily::GrandAndUprightPianos,
        crate::book_priors::InstrumentFamily::ElectromechanicalAndPipeKeys,
        crate::book_priors::InstrumentFamily::BowedStrings,
        crate::book_priors::InstrumentFamily::AcousticAndWorldPluckedStrings,
        crate::book_priors::InstrumentFamily::ElectricGuitarsAndBasses,
        crate::book_priors::InstrumentFamily::WoodwindsAndFreeReeds,
        crate::book_priors::InstrumentFamily::BrassInstruments,
        crate::book_priors::InstrumentFamily::TunedAndAcousticPercussion,
        crate::book_priors::InstrumentFamily::HumanVocalArchetypes,
    ];

    pub const fn book_prior_family_label(
        family: crate::book_priors::InstrumentFamily,
    ) -> &'static str {
        match family {
            crate::book_priors::InstrumentFamily::GrandAndUprightPianos => "Grand & Upright Pianos",
            crate::book_priors::InstrumentFamily::ElectromechanicalAndPipeKeys => {
                "Electro-Mech & Pipe Keys"
            }
            crate::book_priors::InstrumentFamily::BowedStrings => "Bowed Strings",
            crate::book_priors::InstrumentFamily::AcousticAndWorldPluckedStrings => {
                "Acoustic & World Plucked"
            }
            crate::book_priors::InstrumentFamily::ElectricGuitarsAndBasses => {
                "Electric Guitars & Basses"
            }
            crate::book_priors::InstrumentFamily::WoodwindsAndFreeReeds => "Woodwinds & Free Reeds",
            crate::book_priors::InstrumentFamily::BrassInstruments => "Brass Instruments",
            crate::book_priors::InstrumentFamily::TunedAndAcousticPercussion => {
                "Tuned & Acoustic Percussion"
            }
            crate::book_priors::InstrumentFamily::HumanVocalArchetypes => "Human Vocal Archetypes",
        }
    }

    pub const fn provenance_tier_badge(tier: crate::book_priors::ProvenanceTier) -> &'static str {
        match tier {
            crate::book_priors::ProvenanceTier::MeasuredSpecimen => "Measured Specimen",
            crate::book_priors::ProvenanceTier::PublishedModelEngineering => "Published Model Spec",
            crate::book_priors::ProvenanceTier::FamilyAcousticEquation => "Family Acoustic Law",
        }
    }

    /// Resolve the active `CATALOG_204` index from explicit user selection or automatic legacy bridge.
    pub fn resolved_book_prior_index(&self) -> usize {
        let total = crate::book_priors::CATALOG_204.len();
        if let Some(idx) = self.book_prior_override_idx {
            return idx.min(total.saturating_sub(1));
        }
        let cur = self.current_source_entry();
        if let Some(bridged) = crate::book_priors::bridge_legacy_studio_source(&cur.id)
            .or_else(|| crate::book_priors::bridge_legacy_studio_source(&cur.name))
        {
            if let Some(pos) = crate::book_priors::CATALOG_204
                .iter()
                .position(|p| p.id == bridged.id)
            {
                return pos;
            }
        }
        0
    }

    /// Return the authoritative physical book prior (`CATALOG_204`) governing Laws 25-28 solidification.
    pub fn resolved_book_prior(&self) -> &'static crate::book_priors::InstrumentBookPrior {
        &crate::book_priors::CATALOG_204[self.resolved_book_prior_index()]
    }

    pub fn is_book_prior_auto_bridged(&self) -> bool {
        self.book_prior_override_idx.is_none()
    }

    pub(super) fn invalidate_cached_hdr_stems(&mut self) {
        self.cached_hdr_stems = None;
        self.cached_hdr_stems_basis_id = None;
        self.cached_hdr_stems_basis_sha256 = None;
        self.last_hdr_solid_telemetry = None;
    }

    pub fn reset_book_prior_to_auto_bridge(&mut self) {
        if self.book_prior_override_idx.is_none() {
            return;
        }
        self.history.push(self.snapshot());
        self.book_prior_override_idx = None;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_book_prior(&mut self, delta: isize) {
        let total = crate::book_priors::CATALOG_204.len();
        if total == 0 || delta == 0 {
            return;
        }
        let cur = self.resolved_book_prior_index();
        let span = total as isize;
        let next = ((cur as isize) + delta.rem_euclid(span)).rem_euclid(span) as usize;
        if self.book_prior_override_idx == Some(next) {
            return;
        }
        self.history.push(self.snapshot());
        self.book_prior_override_idx = Some(next);
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_book_prior_family(&mut self, delta: isize) {
        if delta == 0 {
            return;
        }
        let cur_fam = self.resolved_book_prior().family;
        let fam_pos = Self::BOOK_PRIOR_FAMILIES
            .iter()
            .position(|&f| f == cur_fam)
            .unwrap_or(0);
        let fam_len = Self::BOOK_PRIOR_FAMILIES.len() as isize;
        let next_fam_pos =
            ((fam_pos as isize) + delta.rem_euclid(fam_len)).rem_euclid(fam_len) as usize;
        let target_fam = Self::BOOK_PRIOR_FAMILIES[next_fam_pos];
        if let Some(idx) = crate::book_priors::CATALOG_204
            .iter()
            .position(|p| p.family == target_fam)
        {
            if self.book_prior_override_idx != Some(idx) {
                self.history.push(self.snapshot());
                self.book_prior_override_idx = Some(idx);
                self.invalidate_cached_hdr_stems();
                self.recompute_capture_staleness();
            }
        }
    }

    pub fn set_hdr_solid_enabled(&mut self, enabled: bool) {
        if self.hdr_solid_enabled == enabled {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_enabled = enabled;
        if !enabled {
            self.hdr_solid_controls.solo_discarded_trash_bin = false;
        }
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn toggle_hdr_trash_bin_solo(&mut self) {
        self.history.push(self.snapshot());
        let next_solo = !self.hdr_solid_controls.solo_discarded_trash_bin;
        self.hdr_solid_controls.solo_discarded_trash_bin = next_solo;
        if next_solo && !self.hdr_solid_enabled {
            self.hdr_solid_enabled = true;
        }
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_pluck_snap(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.pluck_snap + delta).clamp(0.50, 1.80);
        if (next - self.hdr_solid_controls.pluck_snap).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.pluck_snap = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_overtone_shimmer(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.overtone_shimmer + delta).clamp(0.00, 2.00);
        if (next - self.hdr_solid_controls.overtone_shimmer).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.overtone_shimmer = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_wooden_body_depth(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.wooden_body_depth + delta).clamp(0.00, 1.50);
        if (next - self.hdr_solid_controls.wooden_body_depth).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.wooden_body_depth = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    pub fn step_hdr_floor_depth(&mut self, delta: f64) {
        if !delta.is_finite() {
            return;
        }
        let next = (self.hdr_solid_controls.floor_depth + delta).clamp(0.60, 2.20);
        if (next - self.hdr_solid_controls.floor_depth).abs() < 1.0e-6 {
            return;
        }
        self.history.push(self.snapshot());
        self.hdr_solid_controls.floor_depth = next;
        self.invalidate_cached_hdr_stems();
        self.recompute_capture_staleness();
    }

    /// Evaluate visible note pitch spines directly from `MonotoneBezierCurve::gpui_cubic_segments()`
    /// so the Zed GPUI spectrogram canvas renders the exact cubic Bezier curve and anchor knots
    /// governing Laws 25-28 vector audio synthesis.
    pub fn bezier_pitch_overlay_strokes(&self, view_range: [f64; 2]) -> Vec<BezierPitchStroke> {
        let (perf_opt, instr_opt) = if self.display.take == DisplayTake::CandidatePreview {
            if let Some(ref cand) = self.candidate_preview {
                (Some(&cand.performance), cand.render_instructions.as_deref())
            } else {
                (
                    self.performance.as_ref(),
                    self.render_instructions.as_deref(),
                )
            }
        } else {
            (
                self.performance.as_ref(),
                self.render_instructions.as_deref(),
            )
        };
        let Some(perf) = perf_opt else {
            return Vec::new();
        };
        let t_lo = view_range[0].min(view_range[1]);
        let t_hi = view_range[0].max(view_range[1]);
        let hop_s = perf.hop_s().max(1.0e-4);
        let mut strokes = Vec::new();

        for (note_idx, note) in perf.notes().iter().enumerate() {
            if note.shape.unpitched_transient
                || note.hz.len() < 2
                || note.end < t_lo
                || note.start > t_hi
            {
                continue;
            }
            let patch = instr_opt.and_then(|ins| ins.patch_for_note(note_idx));
            if patch.and_then(|p| p.muted) == Some(true) {
                continue;
            }
            let curve_opt = patch
                .and_then(|p| p.vector_curves.as_ref())
                .and_then(|vc| vc.pitch_spine_hz.clone())
                .or_else(|| {
                    vx_reperform::vector_bezier::decompose_note_pitch_spine(
                        &note.hz, note.start, hop_s, 6,
                    )
                    .map(|d| d.spine_hz)
                });
            let Some(curve) = curve_opt else {
                continue;
            };
            let segments = curve.gpui_cubic_segments();
            if segments.is_empty() {
                continue;
            }
            let subdiv = 8_usize;
            let mut poly = Vec::with_capacity(segments.len() * subdiv + 1);
            for (seg_idx, &(p0, p3, p1, p2)) in segments.iter().enumerate() {
                let start_step = usize::from(seg_idx > 0);
                for step in start_step..=subdiv {
                    let u = (step as f64) / (subdiv as f64);
                    let om = 1.0 - u;
                    let om2 = om * om;
                    let u2 = u * u;
                    let x = om2 * om * p0[0]
                        + 3.0 * om2 * u * p1[0]
                        + 3.0 * om * u2 * p2[0]
                        + u2 * u * p3[0];
                    let y = om2 * om * p0[1]
                        + 3.0 * om2 * u * p1[1]
                        + 3.0 * om * u2 * p2[1]
                        + u2 * u * p3[1];
                    if x.is_finite() && y.is_finite() && y > 0.0 {
                        poly.push((x, y as f32));
                    }
                }
            }
            let knots: Vec<(f64, f32)> = curve
                .anchors
                .iter()
                .filter(|a| a.time_s.is_finite() && a.value.is_finite() && a.value > 0.0)
                .map(|a| (a.time_s, a.value as f32))
                .collect();
            if poly.len() >= 2 {
                strokes.push((poly, knots, note_idx == self.selected_note_idx));
            }
        }
        strokes
    }

    /// Return editable cubic Bezier pitch spine anchor knots `(note_idx, knot_idx, time_s, hz, is_selected)`
    /// for all visible pitched notes in `view_range` so the GPUI canvas can hit-test and drag knots directly.
    pub fn bezier_pitch_editable_knots(
        &self,
        view_range: [f64; 2],
    ) -> Vec<EditableBezierPitchKnot> {
        if self.display.take == DisplayTake::CandidatePreview {
            return Vec::new();
        }
        let Some(perf) = self.performance.as_ref() else {
            return Vec::new();
        };
        let t_lo = view_range[0].min(view_range[1]);
        let t_hi = view_range[0].max(view_range[1]);
        let hop_s = perf.hop_s().max(1.0e-4);
        let instr_opt = self.render_instructions.as_deref();
        let mut out = Vec::new();

        for (note_idx, note) in perf.notes().iter().enumerate() {
            if note.shape.unpitched_transient
                || note.hz.len() < 2
                || note.end < t_lo
                || note.start > t_hi
            {
                continue;
            }
            let patch = instr_opt.and_then(|ins| ins.patch_for_note(note_idx));
            if patch.and_then(|p| p.muted) == Some(true) {
                continue;
            }
            let curve_opt = patch
                .and_then(|p| p.vector_curves.as_ref())
                .and_then(|vc| vc.pitch_spine_hz.clone())
                .or_else(|| {
                    vx_reperform::vector_bezier::decompose_note_pitch_spine(
                        &note.hz, note.start, hop_s, 6,
                    )
                    .map(|d| d.spine_hz)
                });
            let Some(curve) = curve_opt else {
                continue;
            };
            let selected = note_idx == self.selected_note_idx;
            for (knot_idx, anchor) in curve.anchors.iter().enumerate() {
                if anchor.time_s.is_finite() && anchor.value.is_finite() && anchor.value > 0.0 {
                    out.push((
                        note_idx,
                        knot_idx,
                        anchor.time_s,
                        anchor.value as f32,
                        selected,
                    ));
                }
            }
        }
        out
    }

    /// Return editable 2-D cubic Bezier incoming/outgoing tangent handles for `selected_note_idx`
    /// when visible inside `view_range`.
    pub fn bezier_pitch_selected_handles(
        &self,
        view_range: [f64; 2],
    ) -> Vec<EditableBezierPitchHandle> {
        if self.display.take == DisplayTake::CandidatePreview {
            return Vec::new();
        }
        let Some(perf) = self.performance.as_ref() else {
            return Vec::new();
        };
        let note_idx = self.selected_note_idx;
        let Some(note) = perf.notes().get(note_idx) else {
            return Vec::new();
        };
        let t_lo = view_range[0].min(view_range[1]);
        let t_hi = view_range[0].max(view_range[1]);
        if note.shape.unpitched_transient
            || note.hz.len() < 2
            || note.end < t_lo
            || note.start > t_hi
        {
            return Vec::new();
        }
        let patch = self
            .render_instructions
            .as_deref()
            .and_then(|ins| ins.patch_for_note(note_idx));
        if patch.and_then(|p| p.muted) == Some(true) {
            return Vec::new();
        }
        let hop_s = perf.hop_s().max(1.0e-4);
        let Some(curve) = patch
            .and_then(|p| p.vector_curves.as_ref())
            .and_then(|vc| vc.pitch_spine_hz.clone())
            .or_else(|| {
                vx_reperform::vector_bezier::decompose_note_pitch_spine(
                    &note.hz, note.start, hop_s, 6,
                )
                .map(|d| d.spine_hz)
            })
        else {
            return Vec::new();
        };
        let anchor_count = curve.anchors.len();
        let mut out = Vec::with_capacity(anchor_count * 2);
        for (knot_idx, anchor) in curve.anchors.iter().enumerate() {
            if !anchor.time_s.is_finite() || !anchor.value.is_finite() || anchor.value <= 0.0 {
                continue;
            }
            if knot_idx > 0
                && anchor.handle_in[0].is_finite()
                && anchor.handle_in[1].is_finite()
                && anchor.handle_in[1] > 0.0
            {
                out.push((
                    note_idx,
                    knot_idx,
                    false,
                    anchor.time_s,
                    anchor.value as f32,
                    anchor.handle_in[0],
                    anchor.handle_in[1] as f32,
                ));
            }
            if knot_idx + 1 < anchor_count
                && anchor.handle_out[0].is_finite()
                && anchor.handle_out[1].is_finite()
                && anchor.handle_out[1] > 0.0
            {
                out.push((
                    note_idx,
                    knot_idx,
                    true,
                    anchor.time_s,
                    anchor.value as f32,
                    anchor.handle_out[0],
                    anchor.handle_out[1] as f32,
                ));
            }
        }
        out
    }

    pub fn select_note_index(&mut self, note_idx: usize) {
        let count = self.note_count();
        if count == 0 {
            self.selected_note_idx = 0;
        } else {
            self.selected_note_idx = note_idx.min(count - 1);
        }
    }

    pub fn begin_bezier_knot_gesture(&mut self) {
        if self.knot_gesture_origin.is_none() {
            self.knot_gesture_origin = Some(self.snapshot());
        }
    }

    pub fn commit_bezier_knot_gesture(&mut self) -> bool {
        let Some(origin) = self.knot_gesture_origin.take() else {
            return false;
        };
        if self.snapshot() != origin {
            self.history.push(origin);
            true
        } else {
            false
        }
    }

    /// Update `knot_idx` on `note_idx`'s cubic Bezier `pitch_spine_hz` curve to `target_hz`,
    /// preserving strict time-monotonicity and Fritsch-Carlson overshoot-free tangents.
    pub fn update_note_bezier_pitch_knot_hz(
        &mut self,
        note_idx: usize,
        knot_idx: usize,
        target_hz: f64,
        push_history: bool,
    ) -> Result<(), String> {
        if !target_hz.is_finite() {
            return Err("Target Bezier pitch knot frequency must be finite".to_owned());
        }
        let perf = self
            .performance
            .as_ref()
            .ok_or_else(|| {
                "Regenerate Stage 1 dry audio before editing Bezier pitch knots".to_owned()
            })?
            .clone();
        let note = perf
            .notes()
            .get(note_idx)
            .ok_or_else(|| format!("Note index {note_idx} is out of bounds"))?;
        if note.shape.unpitched_transient || note.hz.len() < 2 {
            return Err("Unpitched transient notes do not carry a Bezier pitch spine".to_owned());
        }
        let max_hz = (f64::from(perf.rate()) * 0.45).clamp(400.0, 12_000.0);
        let clamped_hz = target_hz.clamp(20.0, max_hz);
        let hop_s = perf.hop_s().max(1.0e-4);

        let existing_patch = self
            .render_instructions
            .as_deref()
            .and_then(|ins| ins.patch_for_note(note_idx))
            .cloned();
        let base_curve = existing_patch
            .as_ref()
            .and_then(|p| p.vector_curves.as_ref())
            .and_then(|vc| vc.pitch_spine_hz.clone())
            .or_else(|| {
                vx_reperform::vector_bezier::decompose_note_pitch_spine(
                    &note.hz, note.start, hop_s, 6,
                )
                .map(|d| d.spine_hz)
            })
            .ok_or_else(|| "Unable to build Bezier pitch spine for selected note".to_owned())?;
        if knot_idx >= base_curve.anchors.len() {
            return Err(format!(
                "Bezier knot index {knot_idx} out of bounds ({} anchors)",
                base_curve.anchors.len()
            ));
        }

        let has_custom_handles = base_curve.anchors.windows(2).any(|pair| {
            let dt = pair[1].time_s - pair[0].time_s;
            pair[0].kind == vx_reperform::vector_bezier::BezierAnchorKind::Corner
                || pair[1].kind == vx_reperform::vector_bezier::BezierAnchorKind::Corner
                || (pair[0].handle_out[0] - (pair[0].time_s + dt / 3.0)).abs() > 1.0e-5
                || (pair[1].handle_in[0] - (pair[1].time_s - dt / 3.0)).abs() > 1.0e-5
        });

        let new_curve = if has_custom_handles {
            let mut shifted = base_curve.clone();
            let delta_hz = clamped_hz - shifted.anchors[knot_idx].value;
            shifted.anchors[knot_idx].value = clamped_hz;
            shifted.anchors[knot_idx].handle_in[1] =
                (shifted.anchors[knot_idx].handle_in[1] + delta_hz).clamp(20.0, max_hz);
            shifted.anchors[knot_idx].handle_out[1] =
                (shifted.anchors[knot_idx].handle_out[1] + delta_hz).clamp(20.0, max_hz);
            if shifted.validate().is_ok() {
                shifted
            } else {
                let keyframes: Vec<(f64, f64)> = base_curve
                    .anchors
                    .iter()
                    .enumerate()
                    .map(|(idx, a)| (a.time_s, if idx == knot_idx { clamped_hz } else { a.value }))
                    .collect();
                vx_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&keyframes)
                    .ok_or_else(|| "Failed to construct monotonic Bezier pitch curve".to_owned())?
            }
        } else {
            let keyframes: Vec<(f64, f64)> = base_curve
                .anchors
                .iter()
                .enumerate()
                .map(|(idx, a)| (a.time_s, if idx == knot_idx { clamped_hz } else { a.value }))
                .collect();
            vx_reperform::vector_bezier::MonotoneBezierCurve::from_keyframes(&keyframes)
                .ok_or_else(|| "Failed to construct monotonic Bezier pitch curve".to_owned())?
        };

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Performance evidence digest failed: {e}"))?,
        };
        let mut instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));
        let mut patch =
            existing_patch.unwrap_or_else(|| vx_reperform::reperform::cues::NoteEditPatch {
                index: note_idx,
                ..Default::default()
            });
        patch.index = note_idx;
        let mut vc = patch.vector_curves.take().unwrap_or_default();
        vc.pitch_spine_hz = Some(new_curve);
        patch.vector_curves = Some(vc);
        instr
            .upsert_patch(&perf, patch)
            .map_err(|e| format!("Bezier pitch patch validation failed: {e}"))?;

        if push_history {
            self.history.push(self.snapshot());
        }
        self.selected_note_idx = note_idx;
        self.render_instructions = (!instr.is_empty()).then(|| Arc::new(instr));
        self.note_summaries = Arc::from(
            perf.summarize_notes_with_context(&self.voicing, self.render_instructions.as_deref()),
        );
        self.recompute_capture_staleness();
        Ok(())
    }

    /// Shape a 2-D cubic Bezier incoming (`is_out_handle == false`) or outgoing (`is_out_handle == true`)
    /// tangent handle on `note_idx`'s `pitch_spine_hz` curve while guaranteeing strict time-monotonicity
    /// (`handle_in[0] in [prev.time_s, anchor.time_s]`, `handle_out[0] in [anchor.time_s, next.time_s]`).
    /// When `symmetric_smooth` is `true`, mirrors the tangent slope smoothly onto the opposite handle;
    /// when `false` (e.g. `Alt`-drag), switches the anchor to `BezierAnchorKind::Corner` for independent inflection.
    #[allow(clippy::too_many_arguments)]
    pub fn update_note_bezier_pitch_handle(
        &mut self,
        note_idx: usize,
        knot_idx: usize,
        is_out_handle: bool,
        target_time_s: f64,
        target_hz: f64,
        symmetric_smooth: bool,
        push_history: bool,
    ) -> Result<(), String> {
        if !target_time_s.is_finite() || !target_hz.is_finite() {
            return Err("Target Bezier handle time and frequency must be finite".to_owned());
        }
        let perf = self
            .performance
            .as_ref()
            .ok_or_else(|| {
                "Regenerate Stage 1 dry audio before editing Bezier pitch handles".to_owned()
            })?
            .clone();
        let note = perf
            .notes()
            .get(note_idx)
            .ok_or_else(|| format!("Note index {note_idx} is out of bounds"))?;
        if note.shape.unpitched_transient || note.hz.len() < 2 {
            return Err("Unpitched transient notes do not carry a Bezier pitch spine".to_owned());
        }
        let max_hz = (f64::from(perf.rate()) * 0.45).clamp(400.0, 12_000.0);
        let clamped_hz = target_hz.clamp(20.0, max_hz);
        let hop_s = perf.hop_s().max(1.0e-4);

        let existing_patch = self
            .render_instructions
            .as_deref()
            .and_then(|ins| ins.patch_for_note(note_idx))
            .cloned();
        let mut new_curve = existing_patch
            .as_ref()
            .and_then(|p| p.vector_curves.as_ref())
            .and_then(|vc| vc.pitch_spine_hz.clone())
            .or_else(|| {
                vx_reperform::vector_bezier::decompose_note_pitch_spine(
                    &note.hz, note.start, hop_s, 6,
                )
                .map(|d| d.spine_hz)
            })
            .ok_or_else(|| "Unable to build Bezier pitch spine for selected note".to_owned())?;
        let anchor_count = new_curve.anchors.len();
        if knot_idx >= anchor_count {
            return Err(format!(
                "Bezier knot index {knot_idx} out of bounds ({anchor_count} anchors)"
            ));
        }

        let anchor_t = new_curve.anchors[knot_idx].time_s;
        let anchor_v = new_curve.anchors[knot_idx].value;
        if is_out_handle {
            if knot_idx + 1 >= anchor_count {
                return Err("Final Bezier anchor has no outgoing segment handle".to_owned());
            }
            let next_t = new_curve.anchors[knot_idx + 1].time_s;
            let clamped_t = target_time_s.clamp(anchor_t, next_t);
            new_curve.anchors[knot_idx].handle_out = [clamped_t, clamped_hz];
            if symmetric_smooth && knot_idx > 0 {
                let prev_t = new_curve.anchors[knot_idx - 1].time_s;
                let cur_in_t = new_curve.anchors[knot_idx].handle_in[0].clamp(prev_t, anchor_t);
                let dt_in = (anchor_t - cur_in_t).max(0.0);
                let dt_out = clamped_t - anchor_t;
                let mirrored_hz = if dt_out > 1.0e-6 {
                    let slope = (clamped_hz - anchor_v) / dt_out;
                    (anchor_v - slope * dt_in).clamp(20.0, max_hz)
                } else {
                    anchor_v
                };
                new_curve.anchors[knot_idx].handle_in = [anchor_t - dt_in, mirrored_hz];
                new_curve.anchors[knot_idx].kind =
                    vx_reperform::vector_bezier::BezierAnchorKind::Smooth;
            } else if !symmetric_smooth {
                new_curve.anchors[knot_idx].kind =
                    vx_reperform::vector_bezier::BezierAnchorKind::Corner;
            }
        } else {
            if knot_idx == 0 {
                return Err("Initial Bezier anchor has no incoming segment handle".to_owned());
            }
            let prev_t = new_curve.anchors[knot_idx - 1].time_s;
            let clamped_t = target_time_s.clamp(prev_t, anchor_t);
            new_curve.anchors[knot_idx].handle_in = [clamped_t, clamped_hz];
            if symmetric_smooth && knot_idx + 1 < anchor_count {
                let next_t = new_curve.anchors[knot_idx + 1].time_s;
                let cur_out_t = new_curve.anchors[knot_idx].handle_out[0].clamp(anchor_t, next_t);
                let dt_out = (cur_out_t - anchor_t).max(0.0);
                let dt_in = anchor_t - clamped_t;
                let mirrored_hz = if dt_in > 1.0e-6 {
                    let slope = (anchor_v - clamped_hz) / dt_in;
                    (anchor_v + slope * dt_out).clamp(20.0, max_hz)
                } else {
                    anchor_v
                };
                new_curve.anchors[knot_idx].handle_out = [anchor_t + dt_out, mirrored_hz];
                new_curve.anchors[knot_idx].kind =
                    vx_reperform::vector_bezier::BezierAnchorKind::Smooth;
            } else if !symmetric_smooth {
                new_curve.anchors[knot_idx].kind =
                    vx_reperform::vector_bezier::BezierAnchorKind::Corner;
            }
        }

        new_curve.validate()?;

        let ev_sha = match &self.evidence_sha256 {
            Some(sha) => sha.clone(),
            None => perf
                .evidence_sha256()
                .map_err(|e| format!("Performance evidence digest failed: {e}"))?,
        };
        let mut instr = self
            .render_instructions
            .as_deref()
            .cloned()
            .unwrap_or_else(|| reperform::DryRenderInstructions::new(ev_sha));
        let mut patch =
            existing_patch.unwrap_or_else(|| vx_reperform::reperform::cues::NoteEditPatch {
                index: note_idx,
                ..Default::default()
            });
        patch.index = note_idx;
        let mut vc = patch.vector_curves.take().unwrap_or_default();
        vc.pitch_spine_hz = Some(new_curve);
        patch.vector_curves = Some(vc);
        instr
            .upsert_patch(&perf, patch)
            .map_err(|e| format!("Bezier pitch handle patch validation failed: {e}"))?;

        if push_history {
            self.history.push(self.snapshot());
        }
        self.selected_note_idx = note_idx;
        self.render_instructions = (!instr.is_empty()).then(|| Arc::new(instr));
        self.note_summaries = Arc::from(
            perf.summarize_notes_with_context(&self.voicing, self.render_instructions.as_deref()),
        );
        self.recompute_capture_staleness();
        Ok(())
    }

    pub(super) fn dry_config_digest_parts(
        source_id: &str,
        voicing: &VoicingControls,
        instructions: Option<&reperform::DryRenderInstructions>,
    ) -> String {
        #[derive(Serialize)]
        struct DryCfg<'a> {
            source_id: &'a str,
            voicing: &'a VoicingControls,
            #[serde(skip_serializing_if = "Option::is_none")]
            instructions: Option<&'a reperform::DryRenderInstructions>,
        }
        config_digest(&DryCfg {
            source_id,
            voicing,
            instructions: instructions.filter(|i| !i.is_empty()),
        })
    }

    pub fn dry_config_digest(&self) -> String {
        Self::dry_config_digest_parts(
            &self.current_source_entry().id,
            &self.voicing,
            self.render_instructions.as_deref(),
        )
    }

    pub(super) fn dry_config_digest_for(
        &self,
        instructions: Option<&reperform::DryRenderInstructions>,
    ) -> String {
        Self::dry_config_digest_parts(&self.current_source_entry().id, &self.voicing, instructions)
    }

    /// Returns true if the current dry artifact was produced with the active source & voicing.
    /// Stage 2 surgical edits inherit their Stage 1 base producing config rather than bypassing staleness (Audit H04).
    pub fn dry_matches_current_config(&self) -> bool {
        let Some(dry) = &self.dry else {
            return false;
        };
        let current_digest = self.dry_config_digest();
        match &self.dry_producing_config {
            Some(prod) => prod.config_digest == current_digest,
            None => dry.config_digest == current_digest,
        }
    }

    /// Returns true when the active dry take represents a bounded excerpt shorter than the loaded source (R15).
    pub fn is_dry_excerpt_truncated(&self) -> bool {
        match (&self.source, self.dry_excerpt_span) {
            (Some(src), Some([s0, s1])) => s0 > 0 || s1 < src.frames,
            (Some(src), None) => self.dry.as_ref().is_some_and(|d| d.frames < src.frames),
            _ => false,
        }
    }

    pub(super) fn resolved_region_edit_for_request(&self) -> (DryRegionEdit, Option<usize>) {
        let mut edit = self.region_edit_draft.clone();
        if let Some([s0, s1]) = self.selection {
            edit.start_s = s0;
            edit.end_s = s1;
        }
        if let Some([flo, fhi]) = self.marquee_hz {
            edit.kind = "marquee".into();
            edit.min_hz = Some(flo);
            edit.max_hz = Some(fhi);
        }
        let eff_action = crate::region_edit::resolve_effective_action(edit.action, &edit.note)
            .unwrap_or(edit.action);
        if eff_action.is_anchor_locked_touchup() {
            if let Some((idx, existing)) =
                self.vector_region_pins
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, p)| {
                        region_pin_overlaps_60pct(
                            p,
                            edit.start_s,
                            edit.end_s,
                            edit.min_hz,
                            edit.max_hz,
                        )
                    })
            {
                edit.pass_step = existing.pass_step.saturating_add(1).clamp(1, 8);
                edit.id = existing.pin_id.clone();
                return (edit, Some(idx));
            }
            edit.pass_step = 1;
            let mut next_num = self
                .vector_region_pins
                .iter()
                .filter_map(|p| p.pin_id.strip_prefix("pin-")?.parse::<u64>().ok())
                .max()
                .and_then(|m| m.checked_add(1))
                .unwrap_or(1);
            let mut next_id = format!("pin-{next_num}");
            let max_probes = self.vector_region_pins.len().saturating_add(2);
            let mut probes = 0_usize;
            while self.vector_region_pins.iter().any(|p| p.pin_id == next_id) {
                probes += 1;
                if probes >= max_probes {
                    next_id = format!("pin-slot-{probes}");
                    while self.vector_region_pins.iter().any(|p| p.pin_id == next_id) {
                        probes = probes.saturating_add(1);
                        next_id = format!("pin-slot-{probes}");
                    }
                    break;
                }
                next_num = next_num.checked_add(1).unwrap_or(1);
                next_id = format!("pin-{next_num}");
            }
            edit.id = next_id;
            return (edit, None);
        }
        (edit, None)
    }

    /// Returns the pass step `1..=8` that the next Vector Touch-Up over the active selection will evaluate.
    pub fn next_touchup_pass_step(&self) -> u8 {
        let (edit, _) = self.resolved_region_edit_for_request();
        edit.pass_step.clamp(1, 8)
    }

    pub(super) fn region_edit_config_digest(&self, edit: &DryRegionEdit) -> String {
        #[derive(Serialize)]
        struct RegionCfg<'a> {
            dry_cfg: String,
            edit: &'a DryRegionEdit,
        }
        config_digest(&RegionCfg {
            dry_cfg: self.dry_config_digest(),
            edit,
        })
    }

    pub fn dry_review_status(&self) -> DryReviewStatus {
        self.dry_review
            .status_for(self.dry.as_ref().map(|d| d.sha256.as_str()))
    }

    /// Returns the currently displayed artifact for visualization and auditioning.
    /// Never substitutes Original when Dry, CandidatePreview, or Capture is requested and unavailable.
    pub fn artifact_for_take(&self, take: DisplayTake) -> Option<Arc<AudioArtifact>> {
        match take {
            DisplayTake::Original => self.source.clone(),
            DisplayTake::Dry => self.dry.clone(),
            DisplayTake::CandidatePreview => self
                .candidate_preview
                .as_ref()
                .map(|cand| cand.artifact.clone()),
            DisplayTake::Capture => self.capture.clone(),
        }
    }

    pub fn active_display_artifact(&self) -> Option<Arc<AudioArtifact>> {
        self.artifact_for_take(self.display.take)
    }
}
