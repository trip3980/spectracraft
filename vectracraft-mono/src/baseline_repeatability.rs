// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Thin facade delegating two-tier deterministic baseline repeatability verification to `vc-qa`.

pub use vc_qa::baseline_repeatability::*;

use crate::{
    app_session::sha256_f32_slice,
    qa,
    reperform::{self, Performance, PitchPlacementMode, VoicingControls},
    studio_catalog::SourceEntry,
    voice_model::VoiceFrameState,
    Result,
};
use std::path::Path;

struct MonoRepeatabilityBackend;

impl RepeatabilityBackend for MonoRepeatabilityBackend {
    fn run_determinism_triple(
        &self,
        samples: &[f32],
        rate: u32,
        source: &SourceEntry,
    ) -> Result<DeterminismTripleResult> {
        let voicing = VoicingControls {
            pitch_placement_mode: PitchPlacementMode::Off,
            ..VoicingControls::default()
        };
        let (perf1, _) = reperform::analyze_for_source(samples, rate, source)?;
        let dry1 = perf1.synthesize_dry_for_source_with_voicing(source, &voicing)?;

        let (perf2, _) = reperform::analyze_for_source(samples, rate, source)?;
        let dry2 = perf2.synthesize_dry_for_source_with_voicing(source, &voicing)?;

        // V04 source-free cues-only round-trip replay (zero original samples passed).
        let cues_json = serde_json::to_vec(&perf1)?;
        let perf_v04: Performance = serde_json::from_slice(&cues_json)?;
        perf_v04.validate_source_free_packet()?;
        let dry_v04 = perf_v04.synthesize_dry_for_source_with_voicing(source, &voicing)?;

        let voice_frames = perf1.voice_track().map(|vt| {
            vt.frames
                .iter()
                .map(|f| RepeatabilityVoiceFrame {
                    time_s: f64::from(f.time_s),
                    is_voiced: f.state == VoiceFrameState::Voiced,
                    f0_hz: f.f0_hz,
                })
                .collect()
        });

        Ok(DeterminismTripleResult {
            notes: perf1.notes().to_vec(),
            voice_frames,
            cues_sha256_run1: perf1.evidence_sha256()?,
            cues_sha256_run2: perf2.evidence_sha256()?,
            cues_sha256_v04: perf_v04.evidence_sha256()?,
            dry_pcm_sha256_run1: sha256_f32_slice(&dry1),
            dry_pcm_sha256_run2: sha256_f32_slice(&dry2),
            dry_pcm_sha256_v04: sha256_f32_slice(&dry_v04),
            dry1,
        })
    }

    fn read_mono_wav(&self, path: &Path) -> Result<(u32, Vec<f32>)> {
        let (spec, samples) = qa::read_audio(path)?;
        if spec.channels != 1 {
            return Err(format!("Expected mono WAV, got {} ch", spec.channels).into());
        }
        Ok((spec.sample_rate, samples))
    }

    fn write_dry_wav_sha256(&self, path: &Path, rate: u32, samples: &[f32]) -> Result<String> {
        Ok(crate::pipeline::write_wav_f32_atomic_with_hash(path, rate, samples)?.sha256)
    }
}

/// Run the two-tier baseline repeatability check for `<slot_id>` or `"all"`.
pub fn run_repeat_baseline(
    manifest_path: &Path,
    slot_selector: &str,
    corpus_dir: Option<&Path>,
) -> Result<BaselineRepeatabilityReport> {
    vc_qa::baseline_repeatability::run_repeat_baseline_with_backend(
        manifest_path,
        slot_selector,
        corpus_dir,
        &MonoRepeatabilityBackend,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn workspace_manifest_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("source-qualification/baseline-repeatability-v1.json")
    }

    #[test]
    fn empty_corpus_dir_reports_tier2_not_run_with_exact_missing_count() {
        struct TempDirGuard(PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp_guard = TempDirGuard(std::env::temp_dir().join(format!(
            "vectracraft-empty-corpus-{}-{nanos}",
            std::process::id()
        )));
        let _ = std::fs::create_dir_all(&tmp_guard.0);
        let rep = run_repeat_baseline(&workspace_manifest_path(), "CSB-STR-01", Some(&tmp_guard.0))
            .expect("tier1+empty tier2");
        assert_eq!(rep.overall_status, "PASS");
        let s = &rep.slot_results[0];
        assert_eq!(s.tier2_real_corpus_status, "NOT_RUN");
        assert_eq!(s.tier2_matched_real_count, 0);
        assert_eq!(s.tier2_missing_real_count, 1);
        assert_eq!(s.perceptual_fidelity_status, "NOT_RUN");
    }

    #[test]
    fn all_eight_verified_slots_pass_tier1_determinism_and_accuracy() {
        let rep = run_repeat_baseline(&workspace_manifest_path(), "all", None)
            .expect("all verified baseline slots");
        assert_eq!(
            rep.overall_status,
            "PASS",
            "expected all 8 Tier 1 slots to pass: {:?}",
            rep.slot_results
                .iter()
                .filter(|s| s.overall_status == "FAIL")
                .map(|s| (&s.slot_id, &s.tier1_probe))
                .collect::<Vec<_>>()
        );
        assert_eq!(rep.verified_slots_checked, 8);
        assert_eq!(rep.verified_slots_passed, 8);
        assert_eq!(rep.verified_slots_failed, 0);
        assert_eq!(rep.pending_slots_reported, 1);
        for s in rep.slot_results.iter().take(8) {
            assert_eq!(s.deterministic_repeatability_status, "PASS");
            assert_eq!(s.acoustic_accuracy_status, "PASS");
            assert_eq!(s.perceptual_fidelity_status, "NOT_RUN");
        }
    }
}
