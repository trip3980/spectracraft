// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Two-tier deterministic baseline repeatability verification (`SC-VALIDATE-01`, `SC-REGRESS-01`).
//!
//! Reads `vectracraft-mono/source-qualification/baseline-repeatability-v1.json` and enforces
//! strict separation across four independent measurement dimensions:
//! 1. **Deterministic repeatability**: Run 1 == Run 2 == `V04` cues-only replay SHA-256 parity,
//!    frame-count preservation, and finite PCM output.
//! 2. **Acoustic accuracy**: Fundamental Hz error, octave/subharmonic immunity, simultaneous-voice
//!    retention, and envelope correlation on deterministic physics probes.
//! 3. **Perceptual fidelity**: Always reported honestly as `NOT_RUN` until `V18` blind human
//!    listening review is performed.
//! 4. **Generalization**: Tracks provenance-grouped fixture counts (`development`, `validation`,
//!    `untouched_holdout`, `controlled_synthetic`) and reports optional `--corpus-dir` real-WAV
//!    verification separately without ever fabricating passes for missing recordings.

use crate::{digest, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use vc_instruments::studio_catalog::{self, SourceEntry};
use vc_reperform::reperform::Note;

#[path = "baseline_repeatability_probes.rs"]
mod baseline_repeatability_probes;
use baseline_repeatability_probes::evaluate_probe_accuracy;
pub use baseline_repeatability_probes::{build_probe, ProbeSpec};

/// Default repository-relative path to the versioned baseline repeatability manifest.
pub const DEFAULT_MANIFEST_PATH: &str =
    "vectracraft-mono/source-qualification/baseline-repeatability-v1.json";

/// Supported schema version for `baseline-repeatability-v1.json`.
pub const EXPECTED_SCHEMA_VERSION: &str = "1.0.0";

/// Frozen contract pointer recorded inside the baseline repeatability manifest.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FrozenContractRef {
    pub path: String,
    pub sha256: String,
}

/// One fixture entry bound to a verified clean-family baseline slot.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BaselineFixtureEntry {
    pub fixture_id: String,
    pub fixture_kind: String,
    pub partition: String,
    pub catalog_source_id: String,
    pub source_wav: Option<String>,
    pub source_wav_sha256: Option<String>,
    pub expected_cues_sha256: Option<String>,
    pub expected_dry_wav_sha256: Option<String>,
    pub determinism_cues_match: bool,
    pub determinism_dry_wav_match: bool,
    pub all_checks_passed: bool,
}

/// One verified, protected clean-family baseline slot.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BaselineSlot {
    pub slot_id: String,
    pub family: String,
    pub quality_tier: String,
    pub status: String,
    pub claim_scope: String,
    pub pitch_placement_mode: String,
    pub note_consistency_enabled: bool,
    pub manual_patch_count: usize,
    pub report_path: String,
    pub report_sha256: String,
    pub report_source_manifest_sha256: String,
    pub fixture_count: usize,
    pub passed_fixture_count: usize,
    pub all_fixtures_passed: bool,
    pub catalog_source_ids: Vec<String>,
    pub deterministic_probe_id: String,
    pub perceptual_fidelity_status: String,
    pub fixtures: Vec<BaselineFixtureEntry>,
}

/// Separate template entry for pending work (never counted as verified).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PendingBaselineSlot {
    pub slot_id: String,
    pub family: String,
    pub quality_tier: String,
    pub status: String,
    pub verification_status: String,
    pub note: String,
    pub target_manifest: String,
    pub planned_families: Vec<String>,
}

/// Versioned baseline repeatability manifest loaded from disk.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BaselineRepeatabilityManifest {
    pub schema_version: String,
    pub governing_rules: Vec<String>,
    pub baseline_revision_note: String,
    pub expected_current_source_manifest_sha256: String,
    pub corpus_reports_generated_at_source_manifest_sha256: String,
    pub measurement_dimensions: BTreeMap<String, String>,
    pub verified_slot_count: usize,
    pub verified_fixture_count: usize,
    pub verified_passed_fixture_count: usize,
    pub frozen_contracts: BTreeMap<String, FrozenContractRef>,
    pub slots: Vec<BaselineSlot>,
    pub pending_slots: Vec<PendingBaselineSlot>,
}

/// Contract/integrity check result for a single file on disk.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ContractCheckResult {
    pub name: String,
    pub path: String,
    pub expected_sha256: String,
    pub actual_sha256: Option<String>,
    pub status: String,
}

/// Tier 1 (zero-download) deterministic physics probe outcome for a slot.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Tier1ProbeReport {
    pub probe_id: String,
    pub catalog_source_id: String,
    pub deterministic_repeatability_status: String,
    pub acoustic_accuracy_status: String,
    pub cues_sha256_run1: String,
    pub cues_sha256_run2: String,
    pub cues_sha256_v04: String,
    pub dry_pcm_sha256_run1: String,
    pub dry_pcm_sha256_run2: String,
    pub dry_pcm_sha256_v04: String,
    pub frame_count_match: bool,
    pub all_samples_finite: bool,
    pub non_silent_output: bool,
    pub measured_note_count: usize,
    pub measured_summary: String,
    pub failures: Vec<String>,
}

/// Tier 2 (optional `--corpus-dir`) real-recording repeatability check for one fixture.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Tier2FixtureResult {
    pub fixture_id: String,
    pub status: String,
    pub matched_wav_path: Option<String>,
    pub run1_eq_run2_eq_v04_cues: Option<bool>,
    pub run1_eq_run2_eq_v04_dry_pcm: Option<bool>,
    pub dry_wav_sha256: Option<String>,
    pub expected_dry_wav_sha256: Option<String>,
    pub matches_frozen_dry_wav_sha256: Option<bool>,
    pub note: String,
}

/// Per-slot repeatability result keeping all four measurement dimensions separate.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SlotRepeatabilityResult {
    pub slot_id: String,
    pub family: String,
    pub quality_tier: String,
    pub registry_status: String,
    pub report_integrity_status: String,
    pub deterministic_repeatability_status: String,
    pub acoustic_accuracy_status: String,
    pub perceptual_fidelity_status: String,
    pub generalization_partition_counts: BTreeMap<String, usize>,
    pub tier1_probe: Option<Tier1ProbeReport>,
    pub tier2_real_corpus_status: String,
    pub tier2_matched_real_count: usize,
    pub tier2_missing_real_count: usize,
    pub tier2_fixtures: Vec<Tier2FixtureResult>,
    pub overall_status: String,
    pub notes: Vec<String>,
}

/// Full report emitted by `vectracraft-qa repeat-baseline`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BaselineRepeatabilityReport {
    pub schema_version: String,
    pub manifest_path: String,
    pub requested_slot: String,
    pub corpus_dir_supplied: bool,
    pub current_source_manifest_sha256: Option<String>,
    pub corpus_reports_source_manifest_sha256: String,
    pub contract_checks: Vec<ContractCheckResult>,
    pub verified_slots_checked: usize,
    pub verified_slots_passed: usize,
    pub verified_slots_failed: usize,
    pub pending_slots_reported: usize,
    pub overall_status: String,
    pub slot_results: Vec<SlotRepeatabilityResult>,
}

/// Lightweight voiced-frame projection decoupled from `vectracraft-mono::voice_model`.
#[derive(Clone, Copy, Debug)]
pub struct RepeatabilityVoiceFrame {
    pub time_s: f64,
    pub is_voiced: bool,
    pub f0_hz: Option<f32>,
}

/// Result of running Run 1, Run 2, and V04 cues-only replay on one input signal.
#[derive(Clone, Debug)]
pub struct DeterminismTripleResult {
    pub notes: Vec<Note>,
    pub voice_frames: Option<Vec<RepeatabilityVoiceFrame>>,
    pub dry1: Vec<f32>,
    pub cues_sha256_run1: String,
    pub cues_sha256_run2: String,
    pub cues_sha256_v04: String,
    pub dry_pcm_sha256_run1: String,
    pub dry_pcm_sha256_run2: String,
    pub dry_pcm_sha256_v04: String,
}

/// Acyclic backend seam supplied by `vectracraft-mono` to execute Stage-1 repeatability
/// triples and WAV I/O without creating a circular crate dependency.
pub trait RepeatabilityBackend {
    fn run_determinism_triple(
        &self,
        samples: &[f32],
        rate: u32,
        source: &SourceEntry,
    ) -> Result<DeterminismTripleResult>;

    fn read_mono_wav(&self, path: &Path) -> Result<(u32, Vec<f32>)>;

    fn write_dry_wav_sha256(&self, path: &Path, rate: u32, samples: &[f32]) -> Result<String>;
}

fn sha256_file_if_exists(path: &Path) -> Result<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    Ok(Some(digest::sha256(&bytes)))
}

fn resolve_manifest_relative_path(manifest_path: &Path, rel_or_abs: &str) -> PathBuf {
    let direct = PathBuf::from(rel_or_abs);
    if direct.is_file() || direct.is_absolute() {
        return direct;
    }
    let mut cur = manifest_path.parent();
    for _ in 0..4 {
        let Some(dir) = cur else {
            break;
        };
        let cand = dir.join(rel_or_abs);
        if cand.is_file() {
            return cand;
        }
        cur = dir.parent();
    }
    direct
}

pub fn validate_manifest(manifest: &BaselineRepeatabilityManifest) -> Result<()> {
    if manifest.schema_version != EXPECTED_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported baseline repeatability schema_version '{}' (expected '{}')",
            manifest.schema_version, EXPECTED_SCHEMA_VERSION
        )
        .into());
    }
    let mut seen = BTreeSet::new();
    let mut total_fixtures = 0_usize;
    let mut total_passed = 0_usize;
    for slot in &manifest.slots {
        if !seen.insert(slot.slot_id.as_str()) {
            return Err(format!("Duplicate slot_id '{}' in manifest", slot.slot_id).into());
        }
        if slot.status != "verified_protected" {
            return Err(format!(
                "Slot '{}' in verified `slots` array has invalid status '{}' (pending items belong in `pending_slots`)",
                slot.slot_id, slot.status
            )
            .into());
        }
        if slot.fixtures.len() != slot.fixture_count {
            return Err(format!(
                "Slot '{}' fixture_count ({}) does not match fixtures.len() ({})",
                slot.slot_id,
                slot.fixture_count,
                slot.fixtures.len()
            )
            .into());
        }
        if slot.report_sha256.len() != 64
            || !slot.report_sha256.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(format!(
                "Slot '{}' has malformed report_sha256 '{}'",
                slot.slot_id, slot.report_sha256
            )
            .into());
        }
        if slot.passed_fixture_count > slot.fixture_count {
            return Err(format!(
                "Slot '{}' passed_fixture_count ({}) exceeds fixture_count ({})",
                slot.slot_id, slot.passed_fixture_count, slot.fixture_count
            )
            .into());
        }
        total_fixtures = total_fixtures
            .checked_add(slot.fixture_count)
            .ok_or("Manifest total fixture count overflowed usize")?;
        total_passed = total_passed
            .checked_add(slot.passed_fixture_count)
            .ok_or("Manifest total passed fixture count overflowed usize")?;
    }
    for pending in &manifest.pending_slots {
        if !seen.insert(pending.slot_id.as_str()) {
            return Err(format!(
                "Duplicate slot_id '{}' between slots and pending_slots",
                pending.slot_id
            )
            .into());
        }
        if pending.status != "pending_not_verified" || pending.verification_status == "PASS" {
            return Err(format!(
                "Pending slot '{}' must have status 'pending_not_verified' and must not claim PASS",
                pending.slot_id
            )
            .into());
        }
    }
    if manifest.verified_slot_count != manifest.slots.len() {
        return Err(format!(
            "verified_slot_count ({}) does not match slots.len() ({})",
            manifest.verified_slot_count,
            manifest.slots.len()
        )
        .into());
    }
    if manifest.verified_fixture_count != total_fixtures
        || manifest.verified_passed_fixture_count != total_passed
    {
        return Err(format!(
            "Manifest fixture totals ({}/{}) do not match sum of slots ({}/{})",
            manifest.verified_passed_fixture_count,
            manifest.verified_fixture_count,
            total_passed,
            total_fixtures
        )
        .into());
    }
    Ok(())
}

/// Load and structurally validate a `baseline-repeatability-v1.json` manifest from disk.
pub fn load_manifest(path: &Path) -> Result<BaselineRepeatabilityManifest> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read baseline manifest '{}': {e}", path.display()))?;
    let manifest: BaselineRepeatabilityManifest = serde_json::from_str(&text).map_err(|e| {
        format!(
            "Failed to parse baseline manifest '{}': {e}",
            path.display()
        )
    })?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

fn catalog_source_by_id(id: &str) -> Result<SourceEntry> {
    studio_catalog::load_source_catalog_from_disk_or_embedded()
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("Missing catalog source id '{id}'").into())
}

fn run_tier1_probe(probe_id: &str, backend: &dyn RepeatabilityBackend) -> Result<Tier1ProbeReport> {
    let spec = build_probe(probe_id)?;
    let source = catalog_source_by_id(spec.catalog_source_id)?;
    let triple = backend.run_determinism_triple(&spec.samples, spec.rate, &source)?;

    let cues_det = triple.cues_sha256_run1 == triple.cues_sha256_run2
        && triple.cues_sha256_run1 == triple.cues_sha256_v04;
    let pcm_det = triple.dry_pcm_sha256_run1 == triple.dry_pcm_sha256_run2
        && triple.dry_pcm_sha256_run1 == triple.dry_pcm_sha256_v04;
    let frame_count_match = triple.dry1.len() == spec.samples.len();
    let all_samples_finite = triple.dry1.iter().all(|x| x.is_finite());
    let peak = triple.dry1.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
    let non_silent_output = peak > 1.0e-6;

    let mut failures = Vec::new();
    if !cues_det {
        failures.push("Run 1 / Run 2 / V04 cues SHA-256 mismatch".into());
    }
    if !pcm_det {
        failures.push("Run 1 / Run 2 / V04 dry PCM SHA-256 mismatch".into());
    }
    if !frame_count_match {
        failures.push(format!(
            "Dry frame count {} != input frame count {}",
            triple.dry1.len(),
            spec.samples.len()
        ));
    }
    if !all_samples_finite {
        failures.push("Rendered dry output contained NaN or Inf".into());
    }
    if !non_silent_output {
        failures.push("Rendered dry output was unexpectedly silent".into());
    }
    let det_status =
        if cues_det && pcm_det && frame_count_match && all_samples_finite && non_silent_output {
            "PASS"
        } else {
            "FAIL"
        };

    let (acc_failures, measured_summary) = evaluate_probe_accuracy(
        probe_id,
        &triple.notes,
        triple.voice_frames.as_deref(),
        &spec.samples,
        &triple.dry1,
        spec.rate,
    );
    let acc_status = if acc_failures.is_empty() {
        "PASS"
    } else {
        "FAIL"
    };
    failures.extend(acc_failures);

    Ok(Tier1ProbeReport {
        probe_id: probe_id.to_string(),
        catalog_source_id: spec.catalog_source_id.to_string(),
        deterministic_repeatability_status: det_status.into(),
        acoustic_accuracy_status: acc_status.into(),
        cues_sha256_run1: triple.cues_sha256_run1,
        cues_sha256_run2: triple.cues_sha256_run2,
        cues_sha256_v04: triple.cues_sha256_v04,
        dry_pcm_sha256_run1: triple.dry_pcm_sha256_run1,
        dry_pcm_sha256_run2: triple.dry_pcm_sha256_run2,
        dry_pcm_sha256_v04: triple.dry_pcm_sha256_v04,
        frame_count_match,
        all_samples_finite,
        non_silent_output,
        measured_note_count: triple.notes.len(),
        measured_summary,
        failures,
    })
}

fn index_corpus_wavs(corpus_dir: &Path) -> Result<BTreeMap<String, PathBuf>> {
    const MAX_CORPUS_DIR_DEPTH: usize = 32;
    let mut map = BTreeMap::new();
    let mut stack = vec![(corpus_dir.to_path_buf(), 0_usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if depth < MAX_CORPUS_DIR_DEPTH {
                    stack.push((p, depth + 1));
                }
            } else if ft.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
            {
                if let Ok(Some(hash)) = sha256_file_if_exists(&p) {
                    map.entry(hash).or_insert(p);
                }
            }
        }
    }
    Ok(map)
}

#[path = "baseline_repeatability_runner.rs"]
mod baseline_repeatability_runner;
pub use baseline_repeatability_runner::run_repeat_baseline_with_backend;

#[cfg(test)]
#[path = "baseline_repeatability_tests.rs"]
mod tests;
