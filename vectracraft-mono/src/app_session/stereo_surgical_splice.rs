// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Zero-copy (`0 ULP`) single-channel copy-on-write surgical splicing, Stage-1 stereo stage
//! projection, and non-linear 2-D **Regional Undo (`Restore Box`)**.

use super::smooth_transition_splice::smooth_transition_taper;
use super::stereo_planes::{clean_f64, ChannelDomain, ChannelEditTarget, StereoFaultScanReport};
use super::{ArtifactId, AudioArtifact};
use crate::visualization_stereo::{orthonormal_ms_to_lr, ORTHONORMAL_MS_SCALE};
use std::sync::Arc;

/// Project a synthesized Stage-1 mono physical vector spine onto a two-channel stereo field
/// using the source's broadband energy balance and inter-channel arrival offset (`None` for 1-ch sources).
pub fn project_stage1_dry_stereo_channels(
    synthesized_dry_mono: &[f32],
    source: &AudioArtifact,
    scan: &StereoFaultScanReport,
    stage_width: f64,
) -> Option<(Vec<f32>, Vec<f32>)> {
    let src_r = source.right_samples.as_deref()?;
    let src_l = source.samples.as_ref();
    let n = synthesized_dry_mono.len();
    if n == 0 || src_l.is_empty() || src_r.is_empty() {
        return None;
    }
    let avail = src_l.len().min(src_r.len());
    let lag = scan.interchannel_delay_samples;
    let width = if stage_width.is_finite() {
        stage_width.clamp(0.0, 2.0)
    } else {
        1.0
    };

    let mut l_e = 0.0_f64;
    let mut r_e = 0.0_f64;
    for i in 0..avail.min(n) {
        l_e += clean_f64(src_l[i]).powi(2);
        r_e += clean_f64(src_r[i]).powi(2);
    }
    let tot = (l_e + r_e).max(1.0e-18);
    let g_l = (2.0 * l_e / tot).sqrt().clamp(0.25, 1.75);
    let g_r = (2.0 * r_e / tot).sqrt().clamp(0.25, 1.75);
    let pan_l = 1.0 + (g_l - 1.0) * width.min(1.25);
    let pan_r = 1.0 + (g_r - 1.0) * width.min(1.25);

    let mut out_l = Vec::with_capacity(n);
    let mut out_r = Vec::with_capacity(n);
    for i in 0..n {
        let base_l = clean_f64(synthesized_dry_mono[i]) * pan_l;
        let delayed_idx = ((i as isize) - lag).clamp(0, (n - 1) as isize) as usize;
        let base_r = clean_f64(synthesized_dry_mono[delayed_idx]) * pan_r;
        out_l.push(base_l as f32);
        out_r.push(base_r as f32);
    }
    Some((out_l, out_r))
}

/// Zero-copy (`0 ULP`) copy-on-write channel-targeted surgical splice with raised-cosine Hann boundary feathering.
/// Untouched channel `Arc<[f32]>` pointers are preserved via `Arc::clone` with zero sample rounding!
#[allow(clippy::too_many_arguments)]
pub fn apply_channel_targeted_splice(
    orig_left: &Arc<[f32]>,
    orig_right: Option<&Arc<[f32]>>,
    cand_left: &[f32],
    cand_right: Option<&[f32]>,
    domain: ChannelDomain,
    target: ChannelEditTarget,
    start_frame: usize,
    end_frame: usize,
    feather_frames: usize,
) -> (Arc<[f32]>, Option<Arc<[f32]>>) {
    let n = orig_left.len();
    if n == 0 || start_frame >= end_frame || start_frame >= n {
        return (Arc::clone(orig_left), orig_right.cloned());
    }
    let s0 = start_frame.min(n);
    let s1 = end_frame.min(n);
    let feather = feather_frames.min((s1 - s0) / 2);

    let smooth_blend_slice = |orig: &[f32], edited: &[f32]| -> Vec<f32> {
        let mut out = orig.to_vec();
        let lim = s1.min(edited.len()).min(out.len());
        for idx in s0..lim {
            let dist_in = idx - s0;
            let dist_out = (lim - 1) - idx;
            let w = if feather > 0 && dist_in < feather {
                smooth_transition_taper((dist_in as f64) / (feather as f64))
            } else if feather > 0 && dist_out < feather {
                smooth_transition_taper((dist_out as f64) / (feather as f64))
            } else {
                1.0
            };
            out[idx] = ((1.0 - w) * f64::from(orig[idx]) + w * f64::from(edited[idx])) as f32;
        }
        out
    };

    let Some(orig_r_arc) = orig_right else {
        return (Arc::from(smooth_blend_slice(orig_left, cand_left)), None);
    };
    let cand_r = cand_right.unwrap_or(cand_left);

    match (domain, target) {
        (ChannelDomain::LeftRight, ChannelEditTarget::LeftOrMidOnly) => (
            Arc::from(smooth_blend_slice(orig_left, cand_left)),
            Some(Arc::clone(orig_r_arc)),
        ),
        (ChannelDomain::LeftRight, ChannelEditTarget::RightOrSideOnly) => (
            Arc::clone(orig_left),
            Some(Arc::from(smooth_blend_slice(orig_r_arc, cand_r))),
        ),
        (ChannelDomain::MidSideOrthonormal, ChannelEditTarget::LeftOrMidOnly)
        | (ChannelDomain::MidSideOrthonormal, ChannelEditTarget::RightOrSideOnly) => {
            let mut next_l = orig_left.to_vec();
            let mut next_r = orig_r_arc.to_vec();
            let lim = s1
                .min(next_l.len())
                .min(next_r.len())
                .min(cand_left.len())
                .min(cand_r.len());
            if lim <= s0 {
                return (Arc::clone(orig_left), Some(Arc::clone(orig_r_arc)));
            }
            let mut sub_m = Vec::with_capacity(lim - s0);
            let mut sub_s = Vec::with_capacity(lim - s0);
            for idx in s0..lim {
                let om =
                    (f64::from(orig_left[idx]) + f64::from(orig_r_arc[idx])) * ORTHONORMAL_MS_SCALE;
                let os =
                    (f64::from(orig_left[idx]) - f64::from(orig_r_arc[idx])) * ORTHONORMAL_MS_SCALE;
                let cm =
                    (f64::from(cand_left[idx]) + f64::from(cand_r[idx])) * ORTHONORMAL_MS_SCALE;
                let cs =
                    (f64::from(cand_left[idx]) - f64::from(cand_r[idx])) * ORTHONORMAL_MS_SCALE;

                let dist_in = idx - s0;
                let dist_out = (lim - 1) - idx;
                let w = if feather > 0 && dist_in < feather {
                    smooth_transition_taper((dist_in as f64) / (feather as f64))
                } else if feather > 0 && dist_out < feather {
                    smooth_transition_taper((dist_out as f64) / (feather as f64))
                } else {
                    1.0
                };
                if target == ChannelEditTarget::LeftOrMidOnly {
                    sub_m.push(((1.0 - w) * om + w * cm) as f32);
                    sub_s.push(os as f32);
                } else {
                    sub_m.push(om as f32);
                    sub_s.push(((1.0 - w) * os + w * cs) as f32);
                }
            }
            let (rec_l, rec_r) = orthonormal_ms_to_lr(&sub_m, &sub_s);
            next_l[s0..lim].copy_from_slice(&rec_l);
            next_r[s0..lim].copy_from_slice(&rec_r);
            (Arc::from(next_l), Some(Arc::from(next_r)))
        }
        _ => (
            Arc::from(smooth_blend_slice(orig_left, cand_left)),
            Some(Arc::from(smooth_blend_slice(orig_r_arc, cand_r))),
        ),
    }
}

/// Non-linear **Regional Undo (`Restore Box`)**: restores only `[time_span]` (and optional `[hz_lo, hz_hi]` band)
/// from `reference` onto `current`, keeping every edit outside the box untouched!
#[allow(clippy::too_many_arguments)]
pub fn restore_box_from_reference_artifact(
    current: &AudioArtifact,
    reference: &AudioArtifact,
    domain: ChannelDomain,
    target: ChannelEditTarget,
    time_span: [f64; 2],
    hz_span: Option<[f64; 2]>,
    band_filter_fn: fn(&[f32], u32, f64, f64) -> Vec<f32>,
    new_id: ArtifactId,
) -> Result<AudioArtifact, String> {
    if current.sample_rate != reference.sample_rate {
        return Err("Reference snapshot sample rate differs from active take".to_owned());
    }
    let sr = f64::from(current.sample_rate.max(1));
    let n = current
        .frames
        .min(current.samples.len())
        .min(reference.samples.len());
    if n == 0 {
        return Err("Cannot restore region on empty buffer".to_owned());
    }
    let t0 = time_span[0].min(time_span[1]).max(0.0);
    let t1 = time_span[0].max(time_span[1]).max(t0);
    let s0 = ((t0 * sr).floor() as usize).min(n);
    let s1 = ((t1 * sr).ceil() as usize).clamp(s0, n);
    if s1 <= s0 {
        return Err("Select a non-empty time box before clicking Restore Box".to_owned());
    }
    let feather = ((0.010 * sr).round() as usize).clamp(4, 2048);

    let build_band_candidate = |cur_ch: &[f32], ref_ch: &[f32]| -> Vec<f32> {
        if let Some([f0, f1]) =
            hz_span.filter(|[a, b]| a.is_finite() && b.is_finite() && (b - a).abs() >= 15.0)
        {
            let pad = feather.saturating_mul(4).min(2048);
            let w0 = s0.saturating_sub(pad);
            let w1 = (s1 + pad).min(n);
            let cur_band = band_filter_fn(&cur_ch[w0..w1], current.sample_rate, f0, f1);
            let ref_band = band_filter_fn(&ref_ch[w0..w1], current.sample_rate, f0, f1);
            let mut out = cur_ch.to_vec();
            for i in w0..w1 {
                let k = i - w0;
                if k < cur_band.len() && k < ref_band.len() {
                    out[i] = cur_ch[i] - cur_band[k] + ref_band[k];
                }
            }
            out
        } else {
            ref_ch[..n].to_vec()
        }
    };

    let cand_l = build_band_candidate(&current.samples, &reference.samples);
    let cand_r = match (&current.right_samples, &reference.right_samples) {
        (Some(cr), Some(rr)) => Some(build_band_candidate(cr, rr)),
        (Some(cr), None) => Some(build_band_candidate(cr, &reference.samples)),
        _ => None,
    };

    let (next_l, next_r) = apply_channel_targeted_splice(
        &current.samples,
        current.right_samples.as_ref(),
        &cand_l,
        cand_r.as_deref(),
        domain,
        target,
        s0,
        s1,
        feather,
    );

    AudioArtifact::new_planar_arcs(
        new_id,
        current.origin,
        current.sample_rate,
        next_l,
        next_r,
        Some(current.id),
        format!(
            "restore_box:{}:{}:{}..{}",
            domain.label(),
            target.short_label(domain),
            s0,
            s1
        ),
    )
}

impl super::AppSession {
    /// Recompute live Layer 1 (`Before`) vs Layer 2 (`After`) loudness, True-Peak, hum, clip, and stereo `r` deltas.
    pub fn recompute_layer_comparison(&mut self) {
        let Some(before) = self.source.clone() else {
            self.last_layer_comparison = None;
            return;
        };
        let basis = self
            .capture
            .as_ref()
            .filter(|_| !self.capture_stale)
            .or(self.dry.as_ref())
            .unwrap_or(&before)
            .clone();
        let (_, _, cmp) = super::live_vector_grade::render_live_graded_stereo_buffers(
            &before,
            &basis,
            &self.fault_scan,
            self.expressive_dials,
            self.grade_nodes,
            self.live_monitor_mode,
            self.speaker_target,
        );
        self.last_layer_comparison = Some(cmp);
    }

    /// Materialize and publish `self.live_graded_overlay` so the central stereo spectrogram and Layer 2
    /// waveform update live in real time whenever dials, serial grading nodes, or speaker contours change.
    pub fn rebuild_live_graded_artifact(&mut self) -> Option<Arc<AudioArtifact>> {
        if self.guided_studio.guided_pipeline_active {
            return self.rebuild_guided_studio_artifact(false, false);
        }
        let before = self.source.clone()?;
        let basis = self
            .capture
            .as_ref()
            .filter(|_| !self.capture_stale)
            .or(self.dry.as_ref())
            .unwrap_or(&before)
            .clone();
        let (out_l, out_r, cmp) = super::live_vector_grade::render_live_graded_stereo_buffers(
            &before,
            &basis,
            &self.fault_scan,
            self.expressive_dials,
            self.grade_nodes,
            self.live_monitor_mode,
            self.speaker_target,
        );
        self.last_layer_comparison = Some(cmp);
        let is_stereo = basis.is_true_stereo() || before.is_true_stereo();
        let id = self.allocate_artifact_id();
        let tag = format!(
            "live_grade:n{}{}{}:{:?}:{:?}",
            u8::from(self.grade_nodes.node1_cleanse),
            u8::from(self.grade_nodes.node2_bezier),
            u8::from(self.grade_nodes.node3_body_ms),
            self.live_monitor_mode,
            self.speaker_target
        );
        let art = if is_stereo {
            AudioArtifact::new_stereo(
                id,
                basis.origin,
                basis.sample_rate,
                out_l,
                out_r,
                Some(basis.id),
                tag,
            )
            .ok()?
        } else {
            AudioArtifact::new_planar_arcs(
                id,
                basis.origin,
                basis.sample_rate,
                Arc::from(out_l),
                None,
                Some(basis.id),
                tag,
            )
            .ok()?
        };
        let arc = Arc::new(art);
        self.live_graded_overlay = Some(arc.clone());
        Some(arc)
    }

    /// Return the active live-graded Layer 2 stereo artifact for the real-time canvas spectrogram & waveform,
    /// falling back to `source` when viewing Layer 1 Raw Before or when no live grade overlay is active.
    pub fn live_canvas_display_artifact(&self) -> Option<Arc<AudioArtifact>> {
        if self.live_monitor_mode == super::live_vector_grade::LiveGradeMonitorMode::RawLayer1Before
        {
            return self
                .source
                .clone()
                .or_else(|| self.active_display_artifact());
        }
        self.live_graded_overlay
            .clone()
            .or_else(|| self.active_display_artifact())
    }

    /// Heal all currently active Fault Ghosts directly into `self.dry` (or from `self.source` when `dry` is absent).
    pub fn heal_all_fault_ghosts_into_dry(&mut self) -> Result<usize, String> {
        let before = self
            .source
            .clone()
            .ok_or_else(|| "Load a WAV recording before healing Fault Ghosts".to_owned())?;
        let basis = self.dry.clone().unwrap_or_else(|| before.clone());
        let unhealed = self.fault_scan.ghosts.iter().filter(|g| !g.healed).count();
        if unhealed == 0 {
            return Err("No unhealed Fault Ghosts remain on the active canvas".to_owned());
        }
        let mut dials = self.expressive_dials;
        dials.fault_cleanse = dials.fault_cleanse.max(0.92);
        let (clean_l, clean_r, cmp) = super::live_vector_grade::render_live_graded_stereo_buffers(
            &before,
            &basis,
            &self.fault_scan,
            dials,
            super::live_vector_grade::GradeNodeChain::default(),
            super::live_vector_grade::LiveGradeMonitorMode::LiveLayer2LoudnessMatched,
            super::live_vector_grade::TransducerPreviewTarget::StudioNeutral,
        );
        let id = self.allocate_artifact_id();
        let next_art = AudioArtifact::new_planar_arcs(
            id,
            super::AudioOrigin::Stage2SurgicalDry,
            basis.sample_rate,
            Arc::from(clean_l),
            basis.is_true_stereo().then(|| Arc::from(clean_r)),
            Some(basis.id),
            "fault_ghost_full_cleanse".to_owned(),
        )?;
        self.history.push(self.snapshot());
        for g in &mut self.fault_scan.ghosts {
            g.healed = true;
        }
        let arc = Arc::new(next_art);
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc);
        self.display.take = super::DisplayTake::Dry;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.last_layer_comparison = Some(cmp);
        let _ = self.rebuild_live_graded_artifact();
        Ok(unhealed)
    }

    /// Click-to-heal a single Fault Ghost span by ID with `10 ms` Hann boundary feathering
    /// honoring `self.channel_domain` and `self.channel_edit_target` (`0 ULP` on untouched channel).
    pub fn heal_single_fault_ghost_by_id(
        &mut self,
        ghost_id: &str,
    ) -> Result<&'static str, String> {
        let before = self
            .source
            .clone()
            .ok_or_else(|| "Load a WAV recording before healing a Fault Ghost".to_owned())?;
        let basis = self.dry.clone().unwrap_or_else(|| before.clone());
        let Some(pos) = self
            .fault_scan
            .ghosts
            .iter()
            .position(|g| g.id == ghost_id && !g.healed)
        else {
            return Err(format!(
                "Fault Ghost '{ghost_id}' is already healed or absent"
            ));
        };
        let ghost = self.fault_scan.ghosts[pos].clone();
        let mut dials = self.expressive_dials;
        dials.fault_cleanse = 1.0;
        let (clean_l, clean_r, _) = super::live_vector_grade::render_live_graded_stereo_buffers(
            &before,
            &basis,
            &self.fault_scan,
            dials,
            super::live_vector_grade::GradeNodeChain::default(),
            super::live_vector_grade::LiveGradeMonitorMode::LiveLayer2LoudnessMatched,
            super::live_vector_grade::TransducerPreviewTarget::StudioNeutral,
        );
        let sr = f64::from(basis.sample_rate.max(1));
        let n = basis.frames.min(basis.samples.len());
        let s0 = ((ghost.start_s.max(0.0) * sr).floor() as usize).min(n);
        let s1 = ((ghost.end_s.max(ghost.start_s + 0.004) * sr).ceil() as usize).clamp(s0, n);
        let feather = ((0.010 * sr).round() as usize).clamp(4, 2048);
        let (next_l, next_r) = apply_channel_targeted_splice(
            &basis.samples,
            basis.right_samples.as_ref(),
            &clean_l,
            basis.is_true_stereo().then_some(clean_r.as_slice()),
            self.channel_domain,
            self.channel_edit_target,
            s0,
            s1,
            feather,
        );
        let id = self.allocate_artifact_id();
        let next_art = AudioArtifact::new_planar_arcs(
            id,
            super::AudioOrigin::Stage2SurgicalDry,
            basis.sample_rate,
            next_l,
            next_r,
            Some(basis.id),
            format!("heal_ghost:{ghost_id}"),
        )?;
        self.history.push(self.snapshot());
        self.fault_scan.ghosts[pos].healed = true;
        let arc = Arc::new(next_art);
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc);
        self.display.take = super::DisplayTake::Dry;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        let _ = self.rebuild_live_graded_artifact();
        Ok(ghost.kind.badge_label())
    }

    /// Non-linear **Regional Undo (`Restore Box`)**: heals ONLY the currently selected `selection`
    /// (and optional `marquee_hz` spectral band) from `locked_vector_anchor_dry` or `source`.
    pub fn restore_selected_box_from_reference(&mut self) -> Result<Arc<AudioArtifact>, String> {
        let span = self.selection.ok_or_else(|| {
            "Select a time/frequency box on the canvas before clicking Restore Box".to_owned()
        })?;
        let current = self
            .dry
            .clone()
            .or_else(|| self.source.clone())
            .ok_or_else(|| "No active audio take loaded".to_owned())?;
        let reference = self
            .locked_vector_anchor_dry
            .clone()
            .filter(|a| a.id != current.id && a.sample_rate == current.sample_rate)
            .or_else(|| self.source.clone())
            .ok_or_else(|| "No reference anchor available for Restore Box".to_owned())?;
        let new_id = self.allocate_artifact_id();
        let restored = restore_box_from_reference_artifact(
            &current,
            &reference,
            self.channel_domain,
            self.channel_edit_target,
            span,
            self.marquee_hz,
            super::apply_zero_phase_rbj_bandpass,
            new_id,
        )?;
        self.history.push(self.snapshot());
        let arc = Arc::new(restored);
        self.dry = Some(arc.clone());
        self.unmixed_vector_basis_dry = Some(arc.clone());
        self.display.take = super::DisplayTake::Dry;
        self.dry_review.clear();
        self.recompute_capture_staleness();
        self.recompute_vector_diagnostics();
        let _ = self.rebuild_live_graded_artifact();
        Ok(arc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_only_splice_preserves_right_arc_pointer_with_zero_ulp_drift() {
        let l_orig: Arc<[f32]> = Arc::from(vec![0.25_f32; 4_800]);
        let r_orig: Arc<[f32]> = Arc::from(vec![-0.40_f32; 4_800]);
        let cand_l = vec![0.75_f32; 4_800];
        let cand_r = vec![0.90_f32; 4_800];

        let (out_l, out_r_opt) = apply_channel_targeted_splice(
            &l_orig,
            Some(&r_orig),
            &cand_l,
            Some(&cand_r),
            ChannelDomain::LeftRight,
            ChannelEditTarget::LeftOrMidOnly,
            1_000,
            2_000,
            64,
        );
        let out_r = out_r_opt.expect("stereo right channel preserved");
        assert!(Arc::ptr_eq(&r_orig, &out_r));
        assert_eq!(out_l[500], 0.25_f32);
        assert!((out_l[1_500] - 0.75_f32).abs() < 1.0e-6);
        assert_eq!(out_l[3_000], 0.25_f32);
    }

    #[test]
    fn mid_side_splice_with_short_candidate_returns_untouched_arcs_without_panic() {
        let l_orig: Arc<[f32]> = Arc::from(vec![0.25_f32; 64]);
        let r_orig: Arc<[f32]> = Arc::from(vec![-0.40_f32; 64]);
        let (out_l, out_r_opt) = apply_channel_targeted_splice(
            &l_orig,
            Some(&r_orig),
            &[],
            None,
            ChannelDomain::MidSideOrthonormal,
            ChannelEditTarget::LeftOrMidOnly,
            16,
            32,
            4,
        );
        let out_r = out_r_opt.expect("stereo right channel preserved");
        assert!(Arc::ptr_eq(&l_orig, &out_l));
        assert!(Arc::ptr_eq(&r_orig, &out_r));
    }
}
