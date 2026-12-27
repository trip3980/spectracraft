// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Thin facade delegating manifest-driven source qualification, independent Rust scorers,
//! historical artifact attribution, and 138-source coverage matrix generation to `vc-qa`.

pub use vc_qa::source_qualification::*;

use crate::{
    digest,
    pipeline::{self, PostDryPipelineConfig},
    region_edit::{self, DryRegionEdit, RegionFixAction},
    reperform::{self, EvidenceStatus, Performance, PitchPlacementMode, VoicingControls},
    studio_catalog::{MicEntry, SourceEntry, SurfaceEntry},
    Result,
};
use std::path::Path;

struct MonoQualificationBackend;

impl QualificationBackend for MonoQualificationBackend {
    fn analyze_and_render_case(
        &self,
        samples: &[f32],
        rate: u32,
        source_idx: usize,
        source_entry: &SourceEntry,
        sources: &[SourceEntry],
        mics: &[MicEntry],
        surfaces: &[SurfaceEntry],
        voicing: &VoicingControls,
        check_stage2_to_5_bypass: bool,
    ) -> Result<CaseRenderOutcome> {
        let (cues, analyzer_used_label) =
            reperform::analyze_for_source(samples, rate, source_entry)?;
        let cues_json = serde_json::to_string_pretty(&cues)?;
        let cue_sha = digest::sha256(cues_json.as_bytes());
        debug_assert_eq!(voicing.straighten_mode, reperform::StraightenMode::Off);

        // Source-free round-trip render from serialized cues only (`instructions = None`).
        let cues_reloaded: Performance = serde_json::from_str(&cues_json)?;
        let dry_a =
            cues_reloaded.synthesize_dry_with_instructions(source_entry, voicing, None, None)?;
        let dry_b =
            cues_reloaded.synthesize_dry_with_instructions(source_entry, voicing, None, None)?;

        let mut bypass_failures = Vec::new();
        if check_stage2_to_5_bypass {
            let clip_dur_s = dry_a.len() as f64 / f64::from(rate);
            if clip_dur_s >= 0.05 {
                let zero_edit = DryRegionEdit {
                    id: "qual-stage2-bypass".to_string(),
                    kind: "range".to_string(),
                    start_s: 0.0,
                    end_s: clip_dur_s.min(0.25),
                    min_hz: None,
                    max_hz: None,
                    note: String::new(),
                    action: RegionFixAction::Smooth,
                    strength: 0.0,
                    crossfade_ms: 12.0,
                    pass_step: 1,
                    target_partial_index: None,
                };
                match region_edit::apply_dry_region_edit(
                    &dry_a,
                    &cues_reloaded,
                    source_entry,
                    voicing,
                    &zero_edit,
                ) {
                    Ok(edit_out) => {
                        if edit_out.edited_dry != dry_a || !edit_out.outside_bit_identical {
                            bypass_failures.push(
                                "Bypassed Stage 2 zero-strength region edit did not return bit-identical dry output"
                                    .to_string(),
                            );
                        }
                    }
                    Err(err) => {
                        bypass_failures.push(format!(
                            "Bypassed Stage 2 zero-strength region edit failed: {err}"
                        ));
                    }
                }
            }
            let mut cfg = PostDryPipelineConfig::default();
            cfg.rig.source_index = source_idx;
            cfg.mic_enabled = false;
            cfg.room_enabled = false;
            cfg.plugin_slot.enabled = false;
            let post = pipeline::run_post_dry_pipeline(&dry_a, rate, &cfg, sources, mics, surfaces);
            if post.samples != dry_a {
                bypass_failures.push(
                    "Bypassed Stages 3-5 did not return bit-identical dry output".to_string(),
                );
            }
        }

        let total_frames = cues.frame_evidence.len().max(1);
        let voiced_cue_frames = cues
            .frame_evidence
            .iter()
            .filter(|f| f.status == EvidenceStatus::Supported && f.selected_hz.is_some())
            .count();
        let cue_voiced_fraction = voiced_cue_frames as f64 / total_frames as f64;

        Ok(CaseRenderOutcome {
            analyzer_used_label: analyzer_used_label.to_string(),
            cues_json,
            cue_sha,
            cue_voiced_fraction,
            cue_notes_count: cues.notes.len(),
            dry_a,
            dry_b,
            bypass_failures,
        })
    }

    fn run_legacy_vs_current_routing(
        &self,
        samples: &[f32],
        rate: u32,
        source_entry: &SourceEntry,
        source_cap: reperform::SourceAnalysisCapability,
        voicing: &VoicingControls,
    ) -> Result<RoutingComparisonOutcome> {
        let (legacy_route_cues, legacy_route_analyzer) = match source_cap {
            reperform::SourceAnalysisCapability::SoloVoice => (
                crate::voice_model::analyze_solo_voice_performance(samples, rate)?,
                "voice_model::analyze_solo_voice_performance (current binary routing diagnostic)",
            ),
            reperform::SourceAnalysisCapability::LowRegisterBassPitched => (
                reperform::analyze_low_register_bass(samples, rate)?,
                "reperform::analyze_low_register_bass (current binary routing diagnostic)",
            ),
            _ => (
                reperform::analyze_guitar(samples, rate)?,
                "reperform::analyze_guitar (prototype routing through current renderer — diagnostic only)",
            ),
        };
        let legacy_cues_json = serde_json::to_string_pretty(&legacy_route_cues)?;
        let legacy_cue_sha = digest::sha256(legacy_cues_json.as_bytes());
        let legacy_dry = legacy_route_cues.synthesize_dry_with_instructions(
            source_entry,
            voicing,
            None,
            None,
        )?;

        let (cur_cues, cur_analyzer) = reperform::analyze_for_source(samples, rate, source_entry)?;
        let cur_cues_json = serde_json::to_string_pretty(&cur_cues)?;
        let cur_cue_sha = digest::sha256(cur_cues_json.as_bytes());
        let cur_dry = if cur_cue_sha == legacy_cue_sha {
            legacy_dry.clone()
        } else {
            cur_cues.synthesize_dry_with_instructions(source_entry, voicing, None, None)?
        };

        Ok(RoutingComparisonOutcome {
            legacy_analyzer: legacy_route_analyzer.to_string(),
            legacy_cue_sha,
            legacy_dry,
            current_analyzer: cur_analyzer.to_string(),
            current_cue_sha: cur_cue_sha,
            current_dry: cur_dry,
        })
    }
}

pub fn run_qualification_campaign(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
) -> Result<QualificationRunReport> {
    vc_qa::source_qualification::run_qualification_campaign_with_backend(
        &MonoQualificationBackend,
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
    )
}

pub fn run_qualification_campaign_with_scorer(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
    scorer_version: ScorerVersion,
) -> Result<QualificationRunReport> {
    vc_qa::source_qualification::run_qualification_campaign_with_backend_and_scorer(
        &MonoQualificationBackend,
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
        scorer_version,
    )
}

pub fn run_qualification_campaign_with_options(
    manifest_path: &Path,
    criteria_path: &Path,
    out_dir: &Path,
    case_filter: Option<&str>,
    scorer_version: ScorerVersion,
    pitch_placement_mode: PitchPlacementMode,
) -> Result<QualificationRunReport> {
    vc_qa::source_qualification::run_qualification_campaign_with_backend_and_options(
        &MonoQualificationBackend,
        manifest_path,
        criteria_path,
        out_dir,
        case_filter,
        scorer_version,
        pitch_placement_mode,
    )
}

pub fn run_identical_scorer_baseline_attribution(
    manifest_path: &Path,
    criteria_path: &Path,
    out_json_path: &Path,
) -> Result<serde_json::Value> {
    vc_qa::source_qualification::run_identical_scorer_baseline_attribution_with_backend(
        &MonoQualificationBackend,
        manifest_path,
        criteria_path,
        out_json_path,
    )
}

pub fn package_qualification_evidence(
    manifest_path: &Path,
    criteria_path: &Path,
    package_dir: &Path,
) -> Result<serde_json::Value> {
    vc_qa::source_qualification::package_qualification_evidence_with_backend(
        &MonoQualificationBackend,
        manifest_path,
        criteria_path,
        package_dir,
    )
}

pub fn package_qualification_evidence_with_placement(
    manifest_path: &Path,
    criteria_path: &Path,
    package_dir: &Path,
    pitch_placement_mode: PitchPlacementMode,
) -> Result<serde_json::Value> {
    vc_qa::source_qualification::package_qualification_evidence_with_backend_and_placement(
        &MonoQualificationBackend,
        manifest_path,
        criteria_path,
        package_dir,
        pitch_placement_mode,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio_catalog;
    use std::f64::consts::TAU;

    #[test]
    fn capability_mapping_in_vc_qa_matches_reperform_across_all_138_sources() {
        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        assert_eq!(sources.len(), 138);
        for src in &sources {
            assert_eq!(
                vc_qa::source_qualification::source_analysis_capability(src),
                crate::reperform::source_analysis_capability(src),
                "capability mismatch for '{}'",
                src.id
            );
            let a =
                serde_json::to_value(vc_qa::source_qualification::describe_source_capability(src))
                    .unwrap();
            let b =
                serde_json::to_value(crate::reperform::describe_source_capability(src)).unwrap();
            assert_eq!(a, b, "descriptor mismatch for '{}'", src.id);
        }
    }

    #[test]
    fn missing_real_recording_blocks_without_synthetic_fallback() {
        struct EnvRestoreGuard {
            key: &'static str,
            prev: Option<std::ffi::OsString>,
        }
        impl Drop for EnvRestoreGuard {
            fn drop(&mut self) {
                if let Some(ref val) = self.prev {
                    std::env::set_var(self.key, val);
                } else {
                    std::env::remove_var(self.key);
                }
            }
        }

        let _env_lock = crate::settings_store::test_env_lock()
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let prev = std::env::var_os("VECTRACRAFT_MONNIAUX_WAV");
        let _restore = EnvRestoreGuard {
            key: "VECTRACRAFT_MONNIAUX_WAV",
            prev,
        };
        if std::env::var_os("VECTRACRAFT_MONNIAUX_WAV").is_some() {
            std::env::remove_var("VECTRACRAFT_MONNIAUX_WAV");
        }

        let dir =
            std::env::temp_dir().join(format!("vectracraft-qual-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let report = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("real_monniaux_slow_solo_20110108"),
        )
        .expect("campaign run");
        assert_eq!(report.cases.len(), 1);
        assert_eq!(report.cases[0].overall_automated_status, "BLOCKED");
        assert_eq!(report.cases[0].human_review_status, "NOT RUN");
        assert!(!report.all_required_automated_passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn synthetic_guitar_and_silence_controls_pass_technical_gates() {
        let dir =
            std::env::temp_dir().join(format!("vectracraft-qual-ctrl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let guitar = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("ctrl_guitar_plucked_arpeggio"),
        )
        .expect("guitar control");
        assert_eq!(guitar.cases[0].technical_status, "PASS");
        assert_eq!(guitar.cases[0].human_review_status, "NOT RUN");

        let silence = run_qualification_campaign(
            &manifest_path,
            &criteria_path,
            &dir,
            Some("ctrl_true_silence"),
        )
        .expect("silence control");
        assert_eq!(silence.cases[0].overall_automated_status, "PASS");
        assert_eq!(silence.cases[0].false_voicing_silent_rate, Some(0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expanded_semitone_legato_cello_and_flute_controls_pass_and_simultaneous_chord_is_not_claimed(
    ) {
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-qual-expanded-ctrl-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        for case_id in [
            "ctrl_guitar_semitone_legato",
            "ctrl_bowed_cello_sustained",
            "ctrl_woodwind_flute_sustained",
        ] {
            let rep =
                run_qualification_campaign(&manifest_path, &criteria_path, &dir, Some(case_id))
                    .unwrap_or_else(|e| panic!("run {case_id}: {e}"));
            assert_eq!(
                rep.cases[0].overall_automated_status, "PASS",
                "Expected {case_id} PASS, got {}: {}",
                rep.cases[0].overall_automated_status, rep.cases[0].detail
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_non_guitar_bass_tuba_piccolo_and_vibraphone_controls_pass_qualification() {
        let dir = std::env::temp_dir().join(format!(
            "vectracraft-qual-nonguitar-ctrl-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        for case_id in [
            "ctrl_bass_low_register",
            "ctrl_brass_tuba_low_register",
            "ctrl_woodwind_piccolo_high_register",
            "ctrl_percussion_vibraphone_pitched",
        ] {
            let rep =
                run_qualification_campaign(&manifest_path, &criteria_path, &dir, Some(case_id))
                    .unwrap_or_else(|e| panic!("run {case_id}: {e}"));
            assert_eq!(
                rep.cases[0].overall_automated_status, "PASS",
                "Expected {case_id} PASS, got {}: {}",
                rep.cases[0].overall_automated_status, rep.cases[0].detail
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn priority5_manual_refinements_alter_session_dry_audio_without_affecting_qualification_campaign(
    ) {
        let rate = 48_000u32;
        let fs = f64::from(rate);
        let mut samples = vec![0.0_f32; (rate as f64 * 1.3) as usize];
        let s0 = (0.15 * fs) as usize;
        let s1 = (0.95 * fs) as usize;
        for (i, slot) in samples[s0..s1].iter_mut().enumerate() {
            let lt = i as f64 / fs;
            let env = (lt / 0.008).min(1.0) * (-lt / 0.55).exp();
            let sig = (TAU * 220.0 * lt).sin()
                + 0.45 * (TAU * 440.0 * lt).sin()
                + 0.22 * (TAU * 660.0 * lt).sin();
            *slot = (0.35 * env * sig) as f32;
        }
        let sources = studio_catalog::source_catalog();
        let (_, entry) = studio_catalog::find_source_by_id(
            &sources,
            "strings___plucked_&_fretted_electric_guitar__clean_1x12_open_back_combo_",
        )
        .unwrap();
        let voicing = reperform::VoicingControls::default();

        let (perf, _) = reperform::analyze_for_source(&samples, rate, entry).unwrap();
        let pure_dry = perf
            .synthesize_dry_with_instructions(entry, &voicing, None, None)
            .unwrap();
        let ev_before = perf.evidence_sha256().unwrap();
        assert!(!perf.notes().is_empty());

        let mut instr = reperform::DryRenderInstructions::new(ev_before.clone());
        instr
            .upsert_patch(
                &perf,
                reperform::NoteEditPatch {
                    index: 0,
                    pitch_offset_cents: Some(100.0),
                    pitch_center_blend: Some(0.45),
                    damping_scale: Some(1.30),
                    ..Default::default()
                },
            )
            .unwrap();
        let refined_dry = perf
            .synthesize_dry_with_instructions(entry, &voicing, Some(&instr), None)
            .unwrap();
        assert_eq!(perf.evidence_sha256().unwrap(), ev_before);

        let pure_frames =
            vc_qa::source_qualification::scorer::compute_audio_pitch_frames(&pure_dry, rate);
        let refined_frames =
            vc_qa::source_qualification::scorer::compute_audio_pitch_frames(&refined_dry, rate);
        let median_voiced = |frames: &[(f64, Option<f64>)]| -> f64 {
            let mut v: Vec<f64> = frames
                .iter()
                .filter(|(t, _)| *t >= 0.25 && *t <= 0.75)
                .filter_map(|(_, hz)| *hz)
                .collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v[v.len() / 2]
        };
        let cents_shift: f64 =
            1200.0 * (median_voiced(&refined_frames) / median_voiced(&pure_frames)).log2();
        assert!(
            (cents_shift - 100.0).abs() < 18.0,
            "Expected ~+100c deliberate refinement shift on synthesized dry take, got {cents_shift:.2}c"
        );

        assert!(instr.remove_patch(0));
        assert!(instr.is_empty());
        let restored_dry = perf
            .synthesize_dry_with_instructions(entry, &voicing, Some(&instr), None)
            .unwrap();
        assert_eq!(pure_dry, restored_dry);
        assert_eq!(perf.evidence_sha256().unwrap(), ev_before);
    }

    #[test]
    fn priority5_scorer_identity_and_campaign_separate_a0_and_a1_with_immutable_cue_hashes() {
        let id_off = build_scorer_identity_with_placement(
            ScorerVersion::V2_1PitchCoverage,
            "1.1.0",
            "abc",
            false,
            PitchPlacementMode::Off,
        );
        assert_eq!(id_off.pitch_placement_mode, "off");
        assert!(!id_off.auto_pitch_correction_applied);

        let id_on = build_scorer_identity_with_placement(
            ScorerVersion::V2_1PitchCoverage,
            "1.1.0",
            "abc",
            false,
            PitchPlacementMode::On,
        );
        assert_eq!(id_on.pitch_placement_mode, "on");
        assert!(id_on.auto_pitch_correction_applied);

        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("manifest.json");
        let criteria_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification")
            .join("criteria.json");
        let tmp_dir =
            std::env::temp_dir().join(format!("vectracraft_p5_qual_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let rep_a0 = run_qualification_campaign_with_options(
            &manifest_path,
            &criteria_path,
            &tmp_dir.join("a0"),
            Some("ctrl_woodwind_flute_sustained"),
            ScorerVersion::V2_1PitchCoverage,
            PitchPlacementMode::Off,
        )
        .unwrap();
        let rep_a1 = run_qualification_campaign_with_options(
            &manifest_path,
            &criteria_path,
            &tmp_dir.join("a1"),
            Some("ctrl_woodwind_flute_sustained"),
            ScorerVersion::V2_1PitchCoverage,
            PitchPlacementMode::On,
        )
        .unwrap();
        assert_eq!(rep_a0.scorer_identity.pitch_placement_mode, "off");
        assert_eq!(rep_a1.scorer_identity.pitch_placement_mode, "on");
        assert_eq!(
            rep_a0.cases[0].cue_packet_sha256, rep_a1.cases[0].cue_packet_sha256,
            "A0 and A1 qualification runs must share identical immutable cue_packet_sha256"
        );
        assert_eq!(rep_a0.cases[0].overall_automated_status, "PASS");
        assert_eq!(rep_a1.cases[0].overall_automated_status, "PASS");
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
