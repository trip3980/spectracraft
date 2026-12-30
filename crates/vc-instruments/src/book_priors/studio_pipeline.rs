// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Three-stage physical studio coupling uniting Stage 1 (`CATALOG_204` instrument and vocal
//! physics), Stage 2 (`StudioRig` 3D room geometry and 32 real surface absorption materials),
//! and Stage 3 (972 real microphones, Olson proximity effect, unity-calibrated minimum-phase
//! frequency-response FIRs, and optional beginner character macro presets).
//!
//! Operates in both directions without breaking legacy `StudioRig` configurations:
//! Way-IN (`analyze_way_in_decoloration`) protects non-integer physical partials on tines,
//! undercut marimba bars, chimes, kettles, bells, and Raman tablas while separating close-mic
//! proximity boom and small-room early-reflection boxiness from true Stage-1 body resonances.
//! Way-OUT (`render_way_out_three_stage_studio`) passes a healed and re-bodied dry performance
//! through the 6-band geometric room reflection solver, passive Eyring 8-channel Householder
//! diffuse hall tail, physical microphone proximity filter, digitized 972-mic FIR, and BS.1770
//! loudness metering—remaining a bit-identical dry pass-through whenever virtual room output
//! is bypassed.

use super::{
    bridge_legacy_studio_source, compute_rebody_vector_targets, lookup_book_prior,
    predict_partial_frequencies_hz, InstrumentBookPrior, RebodyVectorTargets,
};
use crate::acoustics_physics::{
    apply_fir, measure_loudness_bs1770, minimum_phase_fir_from_fr_points, LateRoomFdn, PreampStage,
    ProximityFilter,
};
use crate::reference_profiles::loose_profile_library;
use crate::studio_catalog::{
    capture_paths_6band, mic_catalog, render_capture_6band_with_tail, source_catalog,
    surface_catalog, Pattern, RoomPreset, SourceEntry, StudioRig, SurfaceEntry, Timing, BANDS_HZ,
    DIRECT_REF_DISTANCE_M,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Unified session configuration linking Stage-1 physical instrument priors, optional beginner
/// character macros, Way-IN home-mic de-coloration hints, and Way-OUT 3D `StudioRig` capture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreeStageSessionConfig {
    /// Explicit identifier inside `CATALOG_204` (for example `"guarneri_1735_plowden_violin"`
    /// or `"fazioli_f308_concert_grand"`). When `None`, falls back via `studio_rig.source_index`.
    pub explicit_book_prior_id: Option<String>,
    /// Optional beginner macro identifier from `reference_profiles` (`"natural"`, `"analog"`,
    /// or `"digital"`), layered gently without overriding physical partial dispersion.
    pub character_macro_id: Option<String>,
    /// Optional incoming home-recording microphone distance in metres for proximity de-booming.
    pub input_capture_distance_m: Option<f64>,
    /// Optional incoming home-recording microphone polar pattern for proximity de-booming.
    pub input_capture_pattern: Option<Pattern>,
    /// Stage-2 room geometry / 32 surface materials and Stage-3 972-microphone rig.
    pub studio_rig: StudioRig,
    /// Enables Way-OUT virtual room reflection and 972-microphone rendering; `false` yields
    /// bit-identical dry pass-through when `hdr_solid_grading` is `None`.
    pub enable_virtual_room_and_mic_out: bool,
    /// Maximum geometric image-source reflection order (`0..=3`, default `2`).
    pub max_reflection_order: i32,
    /// Optional 4-stage pure-mono Acoustic HDR Peeling, Rosetta-Stone Biharmonic Healing, and
    /// DaVinci Intermediate Logarithmic Zone Grading hook (`None` by default so legacy dry-bypass
    /// and v04 SHA-256 baseline digests remain bit-identical).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hdr_solid_grading: Option<super::hdr_solid_pipeline::HdrSolidGradingControls>,
}

impl Default for ThreeStageSessionConfig {
    fn default() -> Self {
        Self {
            explicit_book_prior_id: None,
            character_macro_id: None,
            input_capture_distance_m: None,
            input_capture_pattern: None,
            studio_rig: StudioRig::default(),
            enable_virtual_room_and_mic_out: false,
            max_reflection_order: 2,
            hdr_solid_grading: None,
        }
    }
}

/// Way-IN diagnostic and partial-protection plan separating room/mic mud from Stage-1 body modes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct InputDecolorationGuard {
    pub resolved_stage1_prior_id: Option<&'static str>,
    pub protected_partials_hz: [f64; 8],
    pub protected_partial_count: usize,
    pub partial_guard_window_cents: f64,
    pub estimated_proximity_excess_125hz_db: f64,
    pub recommended_6band_debox_cut_db: [f64; 6],
    pub macro_adjusted_targets: RebodyVectorTargets,
    pub macro_preamp_drive: f64,
}

/// Way-OUT rendered audio buffer and calibrated studio telemetry across Stages 1, 2, and 3.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreeStageRenderReport {
    pub audio_mono: Vec<f32>,
    pub resolved_stage1_prior_id: Option<&'static str>,
    pub resolved_stage3_mic_label: String,
    pub applied_published_mic_fir: bool,
    pub applied_late_room_fdn: bool,
    pub six_band_drr_db: [Option<f64>; 6],
    pub integrated_lufs: f64,
    pub true_peak_dbtp: f64,
}

/// Resolves the authoritative Stage-1 `InstrumentBookPrior` from an explicit `CATALOG_204` ID
/// or, when absent, bridges `rig.source_index` from legacy `source-profiles-138.json` entries.
pub fn resolve_stage1_prior_for_rig(
    explicit_prior_id: Option<&str>,
    rig: &StudioRig,
    legacy_sources: &[SourceEntry],
) -> Option<&'static InstrumentBookPrior> {
    if let Some(raw_id) = explicit_prior_id {
        let trimmed = raw_id.trim();
        if !trimmed.is_empty() {
            if let Some(found) = lookup_book_prior(trimmed) {
                return Some(found);
            }
            if let Some(bridged) = bridge_legacy_studio_source(trimmed) {
                return Some(bridged);
            }
        }
    }
    let src_entry = legacy_sources.get(rig.source_index)?;
    let id_low = src_entry.id.to_ascii_lowercase();
    if id_low.contains("unknown")
        || id_low.contains("unspecified")
        || id_low.contains("vocal_duo")
        || id_low.contains("a_cappella")
        || id_low.contains("quartet")
        || id_low.contains("choir")
        || id_low.contains("small_acoustic_combo")
        || id_low.contains("overhead_drum_kit")
    {
        return None;
    }
    bridge_legacy_studio_source(&src_entry.id)
        .or_else(|| bridge_legacy_studio_source(&src_entry.name))
        .or_else(|| bridge_legacy_studio_source(&src_entry.family))
}

/// Layers an optional beginner `LooseCharacterProfile` (`"natural"`, `"analog"`, `"digital"`)
/// onto `RebodyVectorTargets` without altering physical `expected_partials_hz` dispersion.
pub fn apply_character_macro_overlay(
    base_targets: RebodyVectorTargets,
    character_macro_id: Option<&str>,
) -> (RebodyVectorTargets, f64) {
    let Some(macro_id) = character_macro_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return (base_targets, 0.0);
    };
    let lib = loose_profile_library();
    let Some(profile) = lib
        .signal_characters
        .iter()
        .find(|c| c.id.eq_ignore_ascii_case(macro_id))
    else {
        return (base_targets, 0.0);
    };

    let mut adjusted = base_targets;
    let base_tilt = if adjusted.dynamic_upper_tilt_boost_db.is_finite() {
        adjusted.dynamic_upper_tilt_boost_db
    } else {
        0.0
    };
    let gentle_tilt_nudge = if profile.warmth_db.is_finite() {
        (-0.45 * profile.warmth_db).clamp(-2.5, 2.5)
    } else {
        0.0
    };
    adjusted.dynamic_upper_tilt_boost_db = (base_tilt + gentle_tilt_nudge).clamp(-12.0, 18.0);
    let drive = if profile.saturation_drive.is_finite() {
        profile.saturation_drive.clamp(0.0, 0.65)
    } else {
        0.0
    };
    (adjusted, drive)
}

/// Computes theoretical spherical-wave pressure-gradient proximity boost in dB at `freq_hz`
/// relative to `DIRECT_REF_DISTANCE_M` (`0.40 m`) following Olson (1957).
#[inline]
pub fn estimate_olson_proximity_excess_db(
    pattern: Pattern,
    distance_m: f64,
    freq_hz: f64,
    speed_of_sound_mps: f64,
) -> f64 {
    let grad = (1.0 - pattern.alpha()).clamp(0.0, 1.0);
    if grad <= 1e-6 {
        return 0.0;
    }
    let r = if distance_m.is_finite() {
        distance_m.clamp(0.04, 8.0)
    } else {
        DIRECT_REF_DISTANCE_M
    };
    let c = if speed_of_sound_mps.is_finite() {
        speed_of_sound_mps.clamp(300.0, 390.0)
    } else {
        343.0
    };
    let safe_freq = if freq_hz.is_finite() {
        freq_hz.max(20.0)
    } else {
        1000.0
    };
    let omega = TAU * safe_freq;
    let near_term = (grad * c / (omega * r)).powi(2);
    let ref_term = (grad * c / (omega * DIRECT_REF_DISTANCE_M)).powi(2);
    let ratio = (1.0 + near_term) / (1.0 + ref_term);
    10.0 * ratio.max(1e-6).log10()
}

/// Way-IN analysis: protects true physical overtones (including non-integer tines, bars, chimes,
/// bells, and tablas) while recommending bounded 6-band cuts for close-mic proximity mud and
/// small-room early-reflection boxiness without starving the instrument's primary body resonances.
pub fn analyze_way_in_decoloration(
    cfg: &ThreeStageSessionConfig,
    f0_hz: f64,
    dynamic_0_to_1: f64,
) -> InputDecolorationGuard {
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    let resolved_prior = resolve_stage1_prior_for_rig(
        cfg.explicit_book_prior_id.as_deref(),
        &cfg.studio_rig,
        &sources,
    );

    let safe_f0 = if f0_hz.is_finite() {
        f0_hz.clamp(20.0, 4200.0)
    } else {
        261.63
    };

    let (base_targets, guard_cents, prior_id) = if let Some(prior) = resolved_prior {
        let targets = compute_rebody_vector_targets(prior, safe_f0, dynamic_0_to_1);
        let raw_p = predict_partial_frequencies_hz(prior, safe_f0);
        let mut exact_targets = targets;
        exact_targets.active_partial_count = raw_p.len().min(8);
        for (dst, &src) in exact_targets
            .expected_partials_hz
            .iter_mut()
            .zip(raw_p.iter().take(8))
        {
            *dst = src;
        }
        let window_cents = prior.pitch_or_tuning_tolerance_cents.clamp(12.0, 45.0);
        (exact_targets, window_cents, Some(prior.id))
    } else {
        let mut neutral_partials = [0.0_f64; 8];
        for (idx, slot) in neutral_partials.iter_mut().enumerate() {
            *slot = safe_f0 * ((idx + 1) as f64);
        }
        let neutral = RebodyVectorTargets {
            expected_partials_hz: neutral_partials,
            active_partial_count: 8,
            warmth_foundation_hz: safe_f0.clamp(80.0, 520.0),
            presence_bridge_hill_hz: 1950.0,
            dynamic_upper_tilt_boost_db: 0.0,
            capture_tail_decay_db_per_s: 3.5,
        };
        (neutral, 25.0, None)
    };

    let (macro_targets, macro_drive) =
        apply_character_macro_overlay(base_targets, cfg.character_macro_id.as_deref());

    let mut clamped_rig = cfg.studio_rig.clone();
    clamped_rig.clamp_all();
    let order = cfg.max_reflection_order.clamp(0, 3);
    let plan = capture_paths_6band(
        &clamped_rig,
        &sources,
        &mics,
        &surfaces,
        order,
        Timing::Physical,
    );

    let in_pat = cfg
        .input_capture_pattern
        .unwrap_or_else(|| clamped_rig.active_mic().effective_pattern(&mics));
    let raw_in_dist = cfg
        .input_capture_distance_m
        .filter(|d| d.is_finite())
        .unwrap_or(plan.distance_m);
    let in_dist = if raw_in_dist.is_finite() {
        raw_in_dist.clamp(0.05, 6.0)
    } else {
        DIRECT_REF_DISTANCE_M
    };

    let prox_125_db =
        estimate_olson_proximity_excess_db(in_pat, in_dist, 125.0, plan.speed_of_sound_mps);

    let mut debox_cuts_db = [0.0_f64; 6];
    for (b_idx, &band_hz) in BANDS_HZ.iter().enumerate() {
        let prox_excess =
            estimate_olson_proximity_excess_db(in_pat, in_dist, band_hz, plan.speed_of_sound_mps)
                .max(0.0);
        let room_excess = plan
            .six_band_drr_db
            .get(b_idx)
            .copied()
            .flatten()
            .filter(|drr_db| drr_db.is_finite())
            .map_or(0.0, |drr_db| (4.0 - drr_db).clamp(0.0, 6.0) * 0.45);

        let raw_cut = -(0.65 * prox_excess + room_excess).clamp(0.0, 7.5);

        let near_warmth = macro_targets.warmth_foundation_hz.is_finite()
            && macro_targets.warmth_foundation_hz > 0.0
            && (band_hz / macro_targets.warmth_foundation_hz).log2().abs() <= 0.55;
        let near_presence = macro_targets.presence_bridge_hill_hz.is_finite()
            && macro_targets.presence_bridge_hill_hz > 0.0
            && (band_hz / macro_targets.presence_bridge_hill_hz)
                .log2()
                .abs()
                <= 0.55;
        debox_cuts_db[b_idx] = if near_warmth || near_presence {
            (raw_cut * 0.45).max(-3.2)
        } else {
            raw_cut
        };
    }

    InputDecolorationGuard {
        resolved_stage1_prior_id: prior_id,
        protected_partials_hz: macro_targets.expected_partials_hz,
        protected_partial_count: macro_targets.active_partial_count,
        partial_guard_window_cents: guard_cents,
        estimated_proximity_excess_125hz_db: prox_125_db,
        recommended_6band_debox_cut_db: debox_cuts_db,
        macro_adjusted_targets: macro_targets,
        macro_preamp_drive: macro_drive,
    }
}

/// Way-OUT studio chain: renders a healed and re-bodied mono track through Stage-2 3D room
/// surfaces (`CapturePlan6` + passive Eyring `LateRoomFdn`) and Stage-3 972-mic capsule physics
/// (`ProximityFilter` + published minimum-phase FIR + optional macro `PreampStage`), remaining
/// a bit-identical dry pass-through whenever `cfg.enable_virtual_room_and_mic_out` is `false`.
pub fn render_way_out_three_stage_studio(
    dry_rebody_mono: &[f32],
    sample_rate: u32,
    cfg: &ThreeStageSessionConfig,
) -> ThreeStageRenderReport {
    let rate = sample_rate.clamp(8_000, 384_000);
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    let mut clamped_rig = cfg.studio_rig.clone();
    clamped_rig.clamp_all();

    let resolved_prior = resolve_stage1_prior_for_rig(
        cfg.explicit_book_prior_id.as_deref(),
        &clamped_rig,
        &sources,
    );
    let prior_id = resolved_prior.map(|p| p.id);

    let slot = clamped_rig.active_mic();
    let mic_entry = mics.get(slot.catalog_index);
    let mic_label = mic_entry.map_or_else(
        || slot.label.clone(),
        |m| format!("{} {}", m.brand, m.model),
    );

    if dry_rebody_mono.is_empty()
        || (!cfg.enable_virtual_room_and_mic_out && cfg.hdr_solid_grading.is_none())
    {
        let passthrough = dry_rebody_mono.to_vec();
        let metrics = measure_loudness_bs1770(&[&passthrough], rate);
        return ThreeStageRenderReport {
            audio_mono: passthrough,
            resolved_stage1_prior_id: prior_id,
            resolved_stage3_mic_label: mic_label,
            applied_published_mic_fir: false,
            applied_late_room_fdn: false,
            six_band_drr_db: [None; 6],
            integrated_lufs: metrics.integrated_lufs,
            true_peak_dbtp: metrics.true_peak_dbtp,
        };
    }

    let clean_input: std::borrow::Cow<'_, [f32]> =
        if let Some(ref hdr_controls) = cfg.hdr_solid_grading {
            let active_prior = resolved_prior.unwrap_or(&super::CATALOG_204[0]);
            let (solid_mono, _trash_mono, _hdr_tel) =
                super::hdr_solid_pipeline::AcousticHdrSolidPipeline::solidify_and_grade_mono(
                    dry_rebody_mono,
                    rate,
                    active_prior,
                    &[],
                    hdr_controls,
                );
            std::borrow::Cow::Owned(solid_mono)
        } else if dry_rebody_mono.iter().any(|s| !s.is_finite()) {
            std::borrow::Cow::Owned(
                dry_rebody_mono
                    .iter()
                    .map(|&s| if s.is_finite() { s } else { 0.0 })
                    .collect(),
            )
        } else {
            std::borrow::Cow::Borrowed(dry_rebody_mono)
        };

    if !cfg.enable_virtual_room_and_mic_out {
        let mut out_mono = clean_input.into_owned();
        for s in &mut out_mono {
            *s = crate::acoustics_physics::flush_subnormal_f32(*s);
        }
        let metrics = measure_loudness_bs1770(&[&out_mono], rate);
        return ThreeStageRenderReport {
            audio_mono: out_mono,
            resolved_stage1_prior_id: prior_id,
            resolved_stage3_mic_label: mic_label,
            applied_published_mic_fir: false,
            applied_late_room_fdn: false,
            six_band_drr_db: [None; 6],
            integrated_lufs: metrics.integrated_lufs,
            true_peak_dbtp: metrics.true_peak_dbtp,
        };
    }

    let order = cfg.max_reflection_order.clamp(0, 3);
    let plan = capture_paths_6band(
        &clamped_rig,
        &sources,
        &mics,
        &surfaces,
        order,
        Timing::Physical,
    );

    let faces_alpha: [[f64; 6]; 6] = clamped_rig.surface_faces.map(|face_idx| {
        surfaces
            .get(face_idx)
            .map_or([1.0; 6], SurfaceEntry::effective_absorption)
    });
    let dims_f64 = clamped_rig.dimensions_m.map(f64::from);

    let mut fdn_opt = match clamped_rig.room_preset {
        RoomPreset::Direct | RoomPreset::Open => None,
        _ => LateRoomFdn::from_room_physics(
            rate,
            dims_f64,
            &faces_alpha,
            plan.speed_of_sound_mps,
            plan.distance_m,
            plan.last_path_s.max(plan.direct_arrival_s + 0.015),
        ),
    };

    let extra_tail_s = fdn_opt
        .as_ref()
        .map_or(0.0, |fdn| fdn.recommended_tail_seconds(60.0, 2.0));

    let mut stage2_audio = render_capture_6band_with_tail(&clean_input, rate, &plan, extra_tail_s);

    let applied_late_room_fdn = if let Some(ref mut fdn) = fdn_opt {
        for (idx, out_s) in stage2_audio.iter_mut().enumerate() {
            let x_in = clean_input.get(idx).copied().map_or(0.0, f64::from);
            let late = crate::acoustics_physics::flush_subnormal_f32(fdn.tick(x_in) as f32);
            *out_s = crate::acoustics_physics::flush_subnormal_f32(*out_s + late);
        }
        true
    } else {
        false
    };

    let active_slot = clamped_rig.active_mic();
    let pat = active_slot.effective_pattern(&mics);
    let mut prox = ProximityFilter::new(rate, pat, plan.distance_m, plan.speed_of_sound_mps);
    let mut stage3_audio = prox.apply_slice(&stage2_audio);

    let mut applied_published_mic_fir = false;
    if let Some(mic) = mic_entry {
        if let Some(fir_kernel) =
            minimum_phase_fir_from_fr_points(&mic.published_fr_points, rate, 64)
        {
            stage3_audio = apply_fir(&stage3_audio, &fir_kernel);
            applied_published_mic_fir = true;
        }
    }

    let (macro_targets, macro_drive) = apply_character_macro_overlay(
        RebodyVectorTargets {
            expected_partials_hz: [0.0; 8],
            active_partial_count: 0,
            warmth_foundation_hz: 200.0,
            presence_bridge_hill_hz: 2000.0,
            dynamic_upper_tilt_boost_db: 0.0,
            capture_tail_decay_db_per_s: 3.0,
        },
        cfg.character_macro_id.as_deref(),
    );
    if macro_targets.dynamic_upper_tilt_boost_db.is_finite()
        && macro_targets.dynamic_upper_tilt_boost_db.abs() > 1.0e-4
    {
        apply_gentle_macro_tilt_shelf(
            &mut stage3_audio,
            rate,
            macro_targets.dynamic_upper_tilt_boost_db,
        );
    }
    if macro_drive > 0.01 {
        let mut preamp = PreampStage::new(rate, macro_drive);
        stage3_audio = preamp.apply_slice(&stage3_audio);
    }
    for s in &mut stage3_audio {
        *s = crate::acoustics_physics::flush_subnormal_f32(*s);
    }

    let metrics = measure_loudness_bs1770(&[&stage3_audio], rate);
    ThreeStageRenderReport {
        audio_mono: stage3_audio,
        resolved_stage1_prior_id: prior_id,
        resolved_stage3_mic_label: mic_label,
        applied_published_mic_fir,
        applied_late_room_fdn,
        six_band_drr_db: plan.six_band_drr_db,
        integrated_lufs: metrics.integrated_lufs,
        true_peak_dbtp: metrics.true_peak_dbtp,
    }
}

/// Applies a bounded, passive first-order TPT spectral-tilt shelf around `950 Hz` when an active
/// Way-OUT session requests a gentle character macro tilt (`"natural"`, `"analog"`, `"digital"`).
fn apply_gentle_macro_tilt_shelf(samples: &mut [f32], sample_rate: u32, tilt_db: f64) {
    if samples.is_empty() || !tilt_db.is_finite() {
        return;
    }
    let clamped_db = tilt_db.clamp(-3.0, 3.0);
    if clamped_db.abs() <= 1.0e-4 {
        return;
    }
    let sr = f64::from(sample_rate.clamp(8_000, 384_000));
    let fc = 950.0_f64.min(0.35 * sr);
    let g = (std::f64::consts::PI * fc / sr).tan();
    let k = g / (1.0 + g);
    let g_low = 10.0_f64.powf((-0.5 * clamped_db) / 20.0);
    let g_high = 10.0_f64.powf((0.5 * clamped_db) / 20.0);
    let mut ic1eq = 0.0_f64;
    for s in samples.iter_mut() {
        let x = if s.is_finite() { f64::from(*s) } else { 0.0 };
        let v = (x - ic1eq) * k;
        let lp = v + ic1eq;
        ic1eq = crate::acoustics_physics::flush_subnormal(lp + v);
        let hp = x - lp;
        let y = g_low * lp + g_high * hp;
        *s = if y.is_finite() {
            crate::acoustics_physics::flush_subnormal_f32(y as f32)
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn legacy_studio_rig_sources_bridge_onto_204_physics_while_unknown_stays_neutral() {
        let sources = source_catalog();
        let mut rig = StudioRig {
            source_index: 0,
            ..StudioRig::default()
        };
        assert!(resolve_stage1_prior_for_rig(None, &rig, &sources).is_none());

        rig.source_index = 1;
        let bridged = resolve_stage1_prior_for_rig(None, &rig, &sources);
        assert!(bridged.is_some());

        let explicit =
            resolve_stage1_prior_for_rig(Some("fazioli_f308_concert_grand"), &rig, &sources);
        assert_eq!(explicit.map(|p| p.id), Some("fazioli_f308_concert_grand"));
    }

    #[test]
    fn way_in_protects_non_integer_rhodes_partials_and_separates_close_mic_boom() {
        let cfg = ThreeStageSessionConfig {
            explicit_book_prior_id: Some("fender_rhodes_mark_i_stage_73".into()),
            character_macro_id: Some("analog".into()),
            input_capture_distance_m: Some(0.08),
            input_capture_pattern: Some(Pattern::Cardioid),
            ..ThreeStageSessionConfig::default()
        };

        let guard = analyze_way_in_decoloration(&cfg, 220.0, 0.80);
        assert_eq!(
            guard.resolved_stage1_prior_id,
            Some("fender_rhodes_mark_i_stage_73")
        );
        assert!((guard.protected_partials_hz[1] - 220.0 * 6.2669).abs() < 0.2);
        assert!(guard.estimated_proximity_excess_125hz_db > 3.0);
        assert!(guard.recommended_6band_debox_cut_db[0] < -1.0);
        assert!(guard.macro_preamp_drive > 0.35);
    }

    #[test]
    fn way_out_bypass_is_bit_identical_and_active_three_stage_chain_renders_cleanly() {
        let rate = 44_100_u32;
        let dry: Vec<f32> = (0..4410)
            .map(|n| {
                let t = (n as f64) / f64::from(rate);
                (0.25 * (2.0 * PI * 261.63 * t).sin()) as f32
            })
            .collect();

        let mut cfg = ThreeStageSessionConfig {
            explicit_book_prior_id: Some("steinway_model_b_211_uiowa".into()),
            enable_virtual_room_and_mic_out: false,
            ..ThreeStageSessionConfig::default()
        };

        let bypassed = render_way_out_three_stage_studio(&dry, rate, &cfg);
        assert_eq!(bypassed.audio_mono, dry);

        cfg.enable_virtual_room_and_mic_out = true;
        cfg.studio_rig.room_preset = RoomPreset::Medium;
        cfg.studio_rig.dimensions_m = RoomPreset::Medium.dimensions_m();
        cfg.studio_rig.surface_faces = RoomPreset::Medium.default_surface_faces();
        cfg.character_macro_id = Some("natural".into());

        let active = render_way_out_three_stage_studio(&dry, rate, &cfg);
        assert!(active.audio_mono.len() > dry.len());
        assert!(active.audio_mono.iter().all(|s| s.is_finite()));
        assert!(active.true_peak_dbtp.is_finite());
    }

    #[test]
    fn non_finite_inputs_never_poison_guards_or_late_room_fdn() {
        assert_eq!(
            estimate_olson_proximity_excess_db(Pattern::Omni, 0.05, 125.0, 343.0),
            0.0
        );
        assert!(estimate_olson_proximity_excess_db(
            Pattern::Cardioid,
            f64::NAN,
            f64::NAN,
            f64::NAN
        )
        .is_finite());

        let mut cfg = ThreeStageSessionConfig {
            explicit_book_prior_id: Some("steinway_model_b_211_uiowa".into()),
            input_capture_distance_m: Some(f64::NAN),
            input_capture_pattern: Some(Pattern::Cardioid),
            enable_virtual_room_and_mic_out: true,
            ..ThreeStageSessionConfig::default()
        };
        cfg.studio_rig.room_preset = RoomPreset::Medium;
        cfg.studio_rig.dimensions_m = RoomPreset::Medium.dimensions_m();
        cfg.studio_rig.surface_faces = RoomPreset::Medium.default_surface_faces();

        let guard = analyze_way_in_decoloration(&cfg, f64::NAN, f64::NAN);
        assert!(guard.estimated_proximity_excess_125hz_db.is_finite());
        assert!(guard
            .recommended_6band_debox_cut_db
            .iter()
            .all(|c| c.is_finite()));
        assert!(guard.protected_partials_hz.iter().all(|p| p.is_finite()));

        let rate = 44_100_u32;
        let mut spiked: Vec<f32> = (0..4410)
            .map(|n| {
                let t = (n as f64) / f64::from(rate);
                (0.25 * (2.0 * PI * 261.63 * t).sin()) as f32
            })
            .collect();
        spiked[10] = f32::NAN;
        spiked[20] = f32::INFINITY;

        let active = render_way_out_three_stage_studio(&spiked, rate, &cfg);
        assert!(active.applied_late_room_fdn);
        assert!(active.audio_mono.iter().all(|s| s.is_finite()));
        assert!(active.true_peak_dbtp.is_finite());
        let tail_energy: f64 = active.audio_mono[4600..]
            .iter()
            .take(4000)
            .map(|&s| f64::from(s) * f64::from(s))
            .sum();
        assert!(
            tail_energy > 1e-6,
            "FDN tail must stay alive after NaN/Inf input spike"
        );
    }

    #[test]
    fn natural_and_digital_character_macros_apply_measurable_way_out_tonal_balance() {
        let rate = 48_000_u32;
        let dry: Vec<f32> = (0..4800)
            .map(|n| {
                let t = (n as f64) / f64::from(rate);
                (0.20 * (2.0 * PI * 180.0 * t).sin() + 0.20 * (2.0 * PI * 3600.0 * t).sin()) as f32
            })
            .collect();

        let mut bypass_cfg = ThreeStageSessionConfig {
            explicit_book_prior_id: Some("steinway_model_b_211_uiowa".into()),
            character_macro_id: Some("natural".into()),
            enable_virtual_room_and_mic_out: false,
            ..ThreeStageSessionConfig::default()
        };
        let bypassed = render_way_out_three_stage_studio(&dry, rate, &bypass_cfg);
        assert_eq!(
            bypassed.audio_mono, dry,
            "Way-OUT bypass must remain bit-identical even when character_macro_id is set"
        );

        bypass_cfg.enable_virtual_room_and_mic_out = true;
        bypass_cfg.character_macro_id = None;
        let neutral_out = render_way_out_three_stage_studio(&dry, rate, &bypass_cfg);

        bypass_cfg.character_macro_id = Some("natural".into());
        let natural_out = render_way_out_three_stage_studio(&dry, rate, &bypass_cfg);

        bypass_cfg.character_macro_id = Some("digital".into());
        let digital_out = render_way_out_three_stage_studio(&dry, rate, &bypass_cfg);

        assert_eq!(neutral_out.audio_mono.len(), natural_out.audio_mono.len());
        let max_diff_nat = neutral_out
            .audio_mono
            .iter()
            .zip(natural_out.audio_mono.iter())
            .map(|(&a, &b)| (f64::from(a) - f64::from(b)).abs())
            .fold(0.0_f64, f64::max);
        let max_diff_dig = neutral_out
            .audio_mono
            .iter()
            .zip(digital_out.audio_mono.iter())
            .map(|(&a, &b)| (f64::from(a) - f64::from(b)).abs())
            .fold(0.0_f64, f64::max);
        assert!(
            max_diff_nat > 1.0e-3,
            "Some(\"natural\") must impart a measurable tonal tilt on active Way-OUT, got {max_diff_nat}"
        );
        assert!(
            max_diff_dig > 5.0e-4,
            "Some(\"digital\") must impart a measurable tonal tilt on active Way-OUT, got {max_diff_dig}"
        );
    }

    #[test]
    fn optional_hdr_solid_grading_hook_solidifies_mono_while_none_preserves_bypass() {
        let rate = 16_000_u32;
        let dry: Vec<f32> = (0..2400)
            .map(|n| {
                let t = (n as f64) / f64::from(rate);
                (0.35 * (2.0 * PI * 220.0 * t).cos() + 0.16 * (2.0 * PI * 440.0 * t).cos()) as f32
            })
            .collect();

        let mut cfg = ThreeStageSessionConfig {
            explicit_book_prior_id: Some("martin_d28_rosewood_dreadnought".into()),
            enable_virtual_room_and_mic_out: false,
            hdr_solid_grading: None,
            ..ThreeStageSessionConfig::default()
        };
        let bypass_report = render_way_out_three_stage_studio(&dry, rate, &cfg);
        assert_eq!(bypass_report.audio_mono, dry);

        cfg.hdr_solid_grading = Some(super::super::hdr_solid_pipeline::HdrSolidGradingControls {
            max_waves_per_slice: 16,
            damaged_cutoff_hz: 600.0,
            ..super::super::hdr_solid_pipeline::HdrSolidGradingControls::default()
        });
        let solid_report = render_way_out_three_stage_studio(&dry, rate, &cfg);
        assert_eq!(solid_report.audio_mono.len(), dry.len());
        assert!(solid_report.audio_mono.iter().all(|s| s.is_finite()));
        assert_ne!(solid_report.audio_mono, dry);
        assert!(solid_report.integrated_lufs.is_finite());
    }

    #[test]
    fn seam08_three_stage_studio_handles_8k_to_384k_micro_buffers_roundtrip_and_subnormal_decay() {
        let mut cfg = ThreeStageSessionConfig {
            explicit_book_prior_id: Some("guarneri_1735_plowden_violin".into()),
            character_macro_id: Some("analog".into()),
            input_capture_distance_m: Some(0.18),
            input_capture_pattern: Some(Pattern::Cardioid),
            enable_virtual_room_and_mic_out: true,
            max_reflection_order: 2,
            ..ThreeStageSessionConfig::default()
        };
        cfg.studio_rig.apply_preset(RoomPreset::Medium);

        // 1. JSON serialization/deserialization round-trip
        let json = serde_json::to_string(&cfg).expect("ThreeStageSessionConfig serializes");
        let roundtrip: ThreeStageSessionConfig =
            serde_json::from_str(&json).expect("ThreeStageSessionConfig deserializes");
        assert_eq!(roundtrip, cfg);

        // 2. Micro-buffers (0, 1, 511 samples) & extreme sample rates (0, 8k, 384k, u32::MAX)
        for &rate in &[0_u32, 8_000, 48_000, 192_000, 384_000, u32::MAX] {
            let empty_rep = render_way_out_three_stage_studio(&[], rate, &cfg);
            assert!(empty_rep.audio_mono.is_empty());
            assert!(empty_rep.integrated_lufs.is_finite());
            assert!(empty_rep.true_peak_dbtp.is_finite());

            for &len in &[1_usize, 511] {
                let mut micro = vec![0.0_f32; len];
                micro[0] = 0.35;
                if len > 2 {
                    micro[1] = f32::NAN;
                    micro[2] = f32::NEG_INFINITY;
                }
                let rep = render_way_out_three_stage_studio(&micro, rate, &cfg);
                assert!(rep.audio_mono.len() > len);
                assert!(
                    rep.audio_mono
                        .iter()
                        .all(|s| s.is_finite() && !s.is_subnormal()),
                    "rate={rate} len={len} produced non-finite or subnormal output"
                );
                assert!(rep.integrated_lufs.is_finite());
                assert!(rep.true_peak_dbtp.is_finite());
            }
        }

        // 3. Unclamped / poisoned deserialized StudioRig geometry heals without OOM or NaN
        let mut poisoned_cfg = cfg.clone();
        poisoned_cfg.studio_rig.dimensions_m = [1.0e6, -25.0, f32::NAN];
        poisoned_cfg.studio_rig.temperature_c = f32::NAN;
        poisoned_cfg.studio_rig.mics.clear();
        let guard = analyze_way_in_decoloration(&poisoned_cfg, 440.0, 0.75);
        assert!(guard.estimated_proximity_excess_125hz_db.is_finite());
        assert!(guard
            .recommended_6band_debox_cut_db
            .iter()
            .all(|v| v.is_finite()));
        let healed_rep =
            render_way_out_three_stage_studio(&[0.25, -0.20, 0.10], 48_000, &poisoned_cfg);
        assert!(!healed_rep.resolved_stage3_mic_label.is_empty());
        assert!(healed_rep
            .audio_mono
            .iter()
            .all(|s| s.is_finite() && !s.is_subnormal()));

        // 4. 10,000-sample post-note silence decay at 384 kHz (including tilt shelf) emits zero subnormals
        let mut impulse_and_silence = vec![0.0_f32; 10_256];
        impulse_and_silence[0] = 1.0e-12;
        let mut shelf_buf = impulse_and_silence.clone();
        apply_gentle_macro_tilt_shelf(&mut shelf_buf, 384_000, 2.0);
        assert!(
            shelf_buf.iter().all(|s| s.is_finite() && !s.is_subnormal()),
            "apply_gentle_macro_tilt_shelf must flush subnormal decay tail at 384 kHz"
        );
        let tail_rep = render_way_out_three_stage_studio(&impulse_and_silence, 384_000, &cfg);
        assert!(
            tail_rep
                .audio_mono
                .iter()
                .all(|s| s.is_finite() && !s.is_subnormal()),
            "Way-OUT 384 kHz tail must contain zero IEEE-754 f32 subnormals"
        );
    }
}
