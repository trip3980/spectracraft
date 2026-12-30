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

fn run_tier2_for_slot(
    slot: &BaselineSlot,
    wav_index: Option<&BTreeMap<String, PathBuf>>,
    backend: &dyn RepeatabilityBackend,
) -> (String, usize, usize, Vec<Tier2FixtureResult>) {
    let real_fixtures: Vec<&BaselineFixtureEntry> = slot
        .fixtures
        .iter()
        .filter(|f| f.fixture_kind == "real_recording")
        .collect();
    let Some(index) = wav_index else {
        return ("NOT_RUN".into(), 0, real_fixtures.len(), Vec::new());
    };
    let mut results = Vec::new();
    let mut matched = 0_usize;
    let mut missing = 0_usize;
    let mut any_fail = false;

    for fx in &real_fixtures {
        let Some(expected_sha) = fx.source_wav_sha256.as_deref() else {
            missing += 1;
            results.push(Tier2FixtureResult {
                fixture_id: fx.fixture_id.clone(),
                status: "NOT_RUN".into(),
                matched_wav_path: None,
                run1_eq_run2_eq_v04_cues: None,
                run1_eq_run2_eq_v04_dry_pcm: None,
                dry_wav_sha256: None,
                expected_dry_wav_sha256: fx.expected_dry_wav_sha256.clone(),
                matches_frozen_dry_wav_sha256: None,
                note: "Fixture lacks source_wav_sha256".into(),
            });
            continue;
        };
        let Some(wav_path) = index.get(expected_sha) else {
            missing += 1;
            results.push(Tier2FixtureResult {
                fixture_id: fx.fixture_id.clone(),
                status: "NOT_RUN".into(),
                matched_wav_path: None,
                run1_eq_run2_eq_v04_cues: None,
                run1_eq_run2_eq_v04_dry_pcm: None,
                dry_wav_sha256: None,
                expected_dry_wav_sha256: fx.expected_dry_wav_sha256.clone(),
                matches_frozen_dry_wav_sha256: None,
                note: "Verified source WAV not present in --corpus-dir".into(),
            });
            continue;
        };
        matched += 1;
        let run_res = (|| -> Result<Tier2FixtureResult> {
            let (sample_rate, samples) = backend.read_mono_wav(wav_path)?;
            let src = catalog_source_by_id(&fx.catalog_source_id)?;
            let triple = backend.run_determinism_triple(&samples, sample_rate, &src)?;
            let cues_det = triple.cues_sha256_run1 == triple.cues_sha256_run2
                && triple.cues_sha256_run1 == triple.cues_sha256_v04;
            let pcm_det = triple.dry_pcm_sha256_run1 == triple.dry_pcm_sha256_run2
                && triple.dry_pcm_sha256_run1 == triple.dry_pcm_sha256_v04;
            let sanitized_id: String = fx
                .fixture_id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let safe_fixture_id = if sanitized_id.is_empty() {
                "fixture"
            } else {
                sanitized_id.as_str()
            };
            let tmp_wav = std::env::temp_dir().join(format!(
                "vectracraft-repeat-{}-{}.wav",
                std::process::id(),
                safe_fixture_id
            ));
            let wav_hash = backend.write_dry_wav_sha256(&tmp_wav, sample_rate, &triple.dry1)?;
            let _ = std::fs::remove_file(&tmp_wav);
            let frozen_match = fx
                .expected_dry_wav_sha256
                .as_deref()
                .map(|exp| exp == wav_hash);
            let status = if cues_det && pcm_det { "PASS" } else { "FAIL" };
            let note = match frozen_match {
                Some(true) => "Run1==Run2==V04 and matches frozen dry WAV SHA-256".into(),
                Some(false) => {
                    "Run1==Run2==V04 deterministic; dry WAV SHA-256 differs from historical report revision".into()
                }
                None => "Run1==Run2==V04 checked; no frozen dry WAV SHA-256 recorded".into(),
            };
            Ok(Tier2FixtureResult {
                fixture_id: fx.fixture_id.clone(),
                status: status.into(),
                matched_wav_path: Some(wav_path.display().to_string()),
                run1_eq_run2_eq_v04_cues: Some(cues_det),
                run1_eq_run2_eq_v04_dry_pcm: Some(pcm_det),
                dry_wav_sha256: Some(wav_hash),
                expected_dry_wav_sha256: fx.expected_dry_wav_sha256.clone(),
                matches_frozen_dry_wav_sha256: frozen_match,
                note,
            })
        })();
        match run_res {
            Ok(r) => {
                if r.status == "FAIL" {
                    any_fail = true;
                }
                results.push(r);
            }
            Err(e) => {
                any_fail = true;
                results.push(Tier2FixtureResult {
                    fixture_id: fx.fixture_id.clone(),
                    status: "FAIL".into(),
                    matched_wav_path: Some(wav_path.display().to_string()),
                    run1_eq_run2_eq_v04_cues: Some(false),
                    run1_eq_run2_eq_v04_dry_pcm: Some(false),
                    dry_wav_sha256: None,
                    expected_dry_wav_sha256: fx.expected_dry_wav_sha256.clone(),
                    matches_frozen_dry_wav_sha256: Some(false),
                    note: format!("Error running Tier 2 check: {e}"),
                });
            }
        }
    }

    let status = if any_fail {
        "FAIL"
    } else if matched == 0 {
        "NOT_RUN"
    } else if missing > 0 {
        "PARTIAL_PASS"
    } else {
        "PASS"
    };
    (status.into(), matched, missing, results)
}

/// Run the two-tier baseline repeatability check for `<slot_id>` or `"all"` using `backend`.
pub fn run_repeat_baseline_with_backend(
    manifest_path: &Path,
    slot_selector: &str,
    corpus_dir: Option<&Path>,
    backend: &dyn RepeatabilityBackend,
) -> Result<BaselineRepeatabilityReport> {
    let manifest = load_manifest(manifest_path)?;
    let selector_upper = slot_selector.trim().to_ascii_uppercase();
    let run_all = selector_upper == "ALL";

    let matched_pending: Vec<&PendingBaselineSlot> = manifest
        .pending_slots
        .iter()
        .filter(|p| !run_all && p.slot_id.eq_ignore_ascii_case(slot_selector.trim()))
        .collect();
    let selected_verified: Vec<&BaselineSlot> = manifest
        .slots
        .iter()
        .filter(|s| run_all || s.slot_id.eq_ignore_ascii_case(slot_selector.trim()))
        .collect();

    if selected_verified.is_empty() && matched_pending.is_empty() {
        let mut known: Vec<&str> = manifest.slots.iter().map(|s| s.slot_id.as_str()).collect();
        known.extend(manifest.pending_slots.iter().map(|p| p.slot_id.as_str()));
        return Err(format!(
            "Unknown baseline slot '{slot_selector}'. Valid slots: all, {}",
            known.join(", ")
        )
        .into());
    }

    let mut contract_checks = Vec::new();
    let mut contracts_ok = true;
    for (name, cref) in &manifest.frozen_contracts {
        let resolved_contract = resolve_manifest_relative_path(manifest_path, &cref.path);
        let actual = sha256_file_if_exists(&resolved_contract)?;
        let status = match actual.as_deref() {
            Some(a) if a == cref.sha256 => "PASS",
            Some(_) => {
                contracts_ok = false;
                "FAIL"
            }
            None => {
                contracts_ok = false;
                "MISSING"
            }
        };
        contract_checks.push(ContractCheckResult {
            name: name.clone(),
            path: cref.path.clone(),
            expected_sha256: cref.sha256.clone(),
            actual_sha256: actual,
            status: status.into(),
        });
    }

    let resolved_source_sha =
        resolve_manifest_relative_path(manifest_path, "vectracraft-mono/SOURCE-SHA256.json");
    let current_source_manifest_sha256 = sha256_file_if_exists(&resolved_source_sha)?;

    let wav_index = match corpus_dir {
        Some(dir) if dir.is_dir() => Some(index_corpus_wavs(dir)?),
        Some(dir) => {
            return Err(format!(
                "Supplied --corpus-dir '{}' is not an existing directory",
                dir.display()
            )
            .into());
        }
        None => None,
    };

    let mut slot_results = Vec::new();
    let mut verified_passed = 0_usize;
    let mut verified_failed = 0_usize;

    for slot in &selected_verified {
        let resolved_report = resolve_manifest_relative_path(manifest_path, &slot.report_path);
        let report_actual = sha256_file_if_exists(&resolved_report)?;
        let report_integrity = match report_actual.as_deref() {
            Some(a) if a == slot.report_sha256 => "PASS",
            Some(_) => "FAIL",
            None => "MISSING",
        };
        let mut partition_counts: BTreeMap<String, usize> = BTreeMap::new();
        for fx in &slot.fixtures {
            *partition_counts.entry(fx.partition.clone()).or_insert(0) += 1;
        }
        let probe = run_tier1_probe(&slot.deterministic_probe_id, backend)?;
        let (t2_status, t2_matched, t2_missing, t2_fixtures) =
            run_tier2_for_slot(slot, wav_index.as_ref(), backend);

        let mut notes = Vec::new();
        if report_integrity == "FAIL" {
            notes.push("Frozen baseline JSON report SHA-256 mismatch".into());
        } else if report_integrity == "MISSING" {
            notes.push("Frozen baseline JSON report file not found relative to cwd".into());
        }
        if t2_status == "NOT_RUN" {
            notes.push("Tier 2 real-corpus WAV check NOT_RUN (supply --corpus-dir to verify real recordings)".into());
        }
        if probe.perceptual_note_needed() {
            notes.push("Perceptual fidelity remains NOT_RUN (V18 blind listening gate)".into());
        }

        let slot_ok = report_integrity == "PASS"
            && probe.deterministic_repeatability_status == "PASS"
            && probe.acoustic_accuracy_status == "PASS"
            && t2_status != "FAIL";
        if slot_ok {
            verified_passed += 1;
        } else {
            verified_failed += 1;
        }

        slot_results.push(SlotRepeatabilityResult {
            slot_id: slot.slot_id.clone(),
            family: slot.family.clone(),
            quality_tier: slot.quality_tier.clone(),
            registry_status: slot.status.clone(),
            report_integrity_status: report_integrity.into(),
            deterministic_repeatability_status: probe.deterministic_repeatability_status.clone(),
            acoustic_accuracy_status: probe.acoustic_accuracy_status.clone(),
            perceptual_fidelity_status: slot.perceptual_fidelity_status.clone(),
            generalization_partition_counts: partition_counts,
            tier1_probe: Some(probe),
            tier2_real_corpus_status: t2_status,
            tier2_matched_real_count: t2_matched,
            tier2_missing_real_count: t2_missing,
            tier2_fixtures: t2_fixtures,
            overall_status: if slot_ok { "PASS" } else { "FAIL" }.into(),
            notes,
        });
    }

    let pending_to_report: Vec<&PendingBaselineSlot> = if run_all {
        manifest.pending_slots.iter().collect()
    } else {
        matched_pending
    };
    for pending in &pending_to_report {
        slot_results.push(SlotRepeatabilityResult {
            slot_id: pending.slot_id.clone(),
            family: pending.family.clone(),
            quality_tier: pending.quality_tier.clone(),
            registry_status: pending.status.clone(),
            report_integrity_status: "NOT_APPLICABLE".into(),
            deterministic_repeatability_status: "NOT_RUN".into(),
            acoustic_accuracy_status: "NOT_RUN".into(),
            perceptual_fidelity_status: "NOT_RUN".into(),
            generalization_partition_counts: BTreeMap::new(),
            tier1_probe: None,
            tier2_real_corpus_status: "NOT_RUN".into(),
            tier2_matched_real_count: 0,
            tier2_missing_real_count: 0,
            tier2_fixtures: Vec::new(),
            overall_status: "NOT_RUN".into(),
            notes: vec![pending.note.clone()],
        });
    }

    let overall_status = if !contracts_ok || verified_failed > 0 {
        "FAIL"
    } else if selected_verified.is_empty() {
        "NOT_RUN"
    } else {
        "PASS"
    };

    Ok(BaselineRepeatabilityReport {
        schema_version: manifest.schema_version,
        manifest_path: manifest_path.display().to_string(),
        requested_slot: slot_selector.to_string(),
        corpus_dir_supplied: corpus_dir.is_some(),
        current_source_manifest_sha256,
        corpus_reports_source_manifest_sha256: manifest
            .corpus_reports_generated_at_source_manifest_sha256,
        contract_checks,
        verified_slots_checked: selected_verified.len(),
        verified_slots_passed: verified_passed,
        verified_slots_failed: verified_failed,
        pending_slots_reported: pending_to_report.len(),
        overall_status: overall_status.into(),
        slot_results,
    })
}

impl Tier1ProbeReport {
    fn perceptual_note_needed(&self) -> bool {
        true
    }
}

#[cfg(test)]
#[path = "baseline_repeatability_tests.rs"]
mod tests;
