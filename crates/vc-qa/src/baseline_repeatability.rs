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
    f64::consts::TAU,
    path::{Path, PathBuf},
};
use vc_instruments::studio_catalog::{self, SourceEntry};
use vc_reperform::reperform::Note;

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

fn note_median_hz(note: &Note) -> Option<f64> {
    let mut hzs: Vec<f64> = note
        .hz
        .iter()
        .copied()
        .filter(|h| h.is_finite() && *h > 0.0)
        .collect();
    if hzs.is_empty() {
        return None;
    }
    hzs.sort_by(f64::total_cmp);
    Some(hzs[hzs.len() / 2])
}

fn cents_error(measured_hz: f64, reference_hz: f64) -> f64 {
    if !measured_hz.is_finite()
        || measured_hz <= 0.0
        || !reference_hz.is_finite()
        || reference_hz <= 0.0
    {
        return f64::INFINITY;
    }
    1200.0 * (measured_hz / reference_hz).log2()
}

fn pearson_r(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 || a[..n].iter().any(|v| !v.is_finite()) || b[..n].iter().any(|v| !v.is_finite()) {
        return 0.0;
    }
    let nf = n as f64;
    let ma = a[..n].iter().sum::<f64>() / nf;
    let mb = b[..n].iter().sum::<f64>() / nf;
    let mut num = 0.0_f64;
    let mut da = 0.0_f64;
    let mut db = 0.0_f64;
    for i in 0..n {
        let xa = a[i] - ma;
        let xb = b[i] - mb;
        num += xa * xb;
        da += xa * xa;
        db += xb * xb;
    }
    let den = da.sqrt() * db.sqrt();
    if !da.is_finite() || !db.is_finite() || !den.is_finite() || !num.is_finite() || den <= 1e-18 {
        0.0
    } else {
        (num / den).clamp(-1.0, 1.0)
    }
}

fn rms_envelope(samples: &[f32], start_idx: usize, end_idx: usize, hop: usize) -> Vec<f64> {
    let mut out = Vec::new();
    if hop == 0 {
        return out;
    }
    let end = end_idx.min(samples.len());
    let mut p = start_idx.min(end);
    while p.saturating_add(hop) <= end {
        let sum_sq: f64 = samples[p..p + hop]
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { f64::from(s) } else { 0.0 };
                v * v
            })
            .sum();
        out.push((sum_sq / hop as f64).sqrt());
        p += hop;
    }
    out
}

fn has_dual_voice_overlap(notes: &[Note], f1: f64, f2: f64, t_lo: f64, t_hi: f64) -> bool {
    let v1_ok = notes.iter().any(|n| {
        n.end > t_lo
            && n.start < t_hi
            && note_median_hz(n).is_some_and(|hz| cents_error(hz, f1).abs() <= 35.0)
    });
    let v2_ok = notes.iter().any(|n| {
        n.end > t_lo
            && n.start < t_hi
            && note_median_hz(n).is_some_and(|hz| cents_error(hz, f2).abs() <= 35.0)
    });
    v1_ok && v2_ok
}

#[allow(clippy::too_many_arguments)]
fn synthesize_harmonic_segment(
    buf: &mut [f32],
    rate: u32,
    t_start: f64,
    t_end: f64,
    f0: f64,
    partials: &[(f64, f64)],
    gain: f64,
    atk_s: f64,
    rel_s: f64,
    decay_tau: Option<f64>,
) {
    let fs = f64::from(rate);
    for (i, sample) in buf.iter_mut().enumerate() {
        let t = i as f64 / fs;
        if t < t_start || t >= t_end {
            continue;
        }
        let dt = t - t_start;
        let rem = t_end - t;
        let env = (dt / atk_s).min(1.0) * (rem / rel_s).min(1.0);
        let mut acc = 0.0_f64;
        for &(h, amp) in partials {
            let decay = match decay_tau {
                Some(tau0) => (-dt / (tau0 / (1.0 + 0.18 * (h - 1.0)))).exp(),
                None => 1.0,
            };
            acc += amp * decay * (TAU * f0 * h * dt + 0.17 * h).sin();
        }
        *sample += (gain * env * acc) as f32;
    }
}

pub struct ProbeSpec {
    pub rate: u32,
    pub catalog_source_id: &'static str,
    pub samples: Vec<f32>,
}

pub fn build_probe(probe_id: &str) -> Result<ProbeSpec> {
    match probe_id {
        "bowed_violin_a4_and_fifth_overlap" => {
            let rate = 48_000_u32;
            let mut s = vec![0.0_f32; (rate as usize) * 3];
            let p: &[(f64, f64)] = &[
                (1.0, 0.55),
                (2.0, 0.80),
                (3.0, 0.45),
                (4.0, 0.25),
                (5.0, 0.15),
                (6.0, 0.10),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.15, 1.08, 440.0, p, 0.12, 0.035, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 440.0, p, 0.11, 0.035, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 659.2551, p, 0.10, 0.035, 0.04, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "strings___bowed_violin__solo_",
                samples: s,
            })
        }
        "bowed_violin_e6_grain_and_fourth_overlap" => {
            let rate = 48_000_u32;
            let mut s = vec![0.0_f32; (rate as usize) * 3];
            let p: &[(f64, f64)] = &[
                (1.0, 0.45),
                (2.0, 0.85),
                (3.0, 0.42),
                (4.0, 0.22),
                (5.0, 0.12),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.15, 1.08, 638.0, p, 0.12, 0.030, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 638.0, p, 0.11, 0.030, 0.04, None,
            );
            synthesize_harmonic_segment(
                &mut s, rate, 1.25, 2.60, 850.67, p, 0.11, 0.030, 0.04, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "strings___bowed_violin__solo_",
                samples: s,
            })
        }
        "bowed_low_cello_and_contrabass_attack" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.8) as usize];
            let p: &[(f64, f64)] = &[
                (1.0, 0.22),
                (2.0, 0.80),
                (3.0, 0.65),
                (4.0, 0.35),
                (5.0, 0.20),
                (6.0, 0.12),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.10, 1.55, 65.4064, p, 0.14, 0.080, 0.05, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "strings___bowed_cello",
                samples: s,
            })
        }
        "plucked_guitar_decay_and_fifth_overlap" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.8) as usize];
            let mut partials = Vec::new();
            for h in 1..=10_u32 {
                let hf = f64::from(h);
                partials.push((hf, 1.0 / hf.powf(1.05)));
            }
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                220.0,
                &partials,
                0.28,
                0.004,
                0.02,
                Some(0.42),
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id:
                    "strings___plucked_&_fretted_acoustic_guitar__dreadnought_steel_",
                samples: s,
            })
        }
        "woodwind_breath_flute_and_weak_h1_reed" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.6) as usize];
            let p: &[(f64, f64)] = &[
                (1.0, 0.12),
                (2.0, 0.96),
                (3.0, 0.34),
                (4.0, 0.24),
                (5.0, 0.12),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.08, 1.40, 330.0, p, 0.18, 0.025, 0.04, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "winds___woodwinds_bassoon",
                samples: s,
            })
        }
        "brass_quiet_pp_46hz_tuba" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.6) as usize];
            let p: &[(f64, f64)] = &[
                (1.0, 0.18),
                (2.0, 0.72),
                (3.0, 0.65),
                (4.0, 0.40),
                (5.0, 0.25),
                (6.0, 0.14),
            ];
            synthesize_harmonic_segment(
                &mut s, rate, 0.08, 1.42, 46.2493, p, 0.0018, 0.035, 0.05, None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "winds___brass_bbb_tuba",
                samples: s,
            })
        }
        "keyboard_piano_c2_and_e4_major_triad" => {
            let rate = 16_000_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.8) as usize];
            let p: &[(f64, f64)] = &[(1.0, 0.85), (2.0, 0.40), (3.0, 0.20), (4.0, 0.10)];
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                329.6276,
                p,
                0.11,
                0.008,
                0.03,
                Some(0.95),
            );
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                415.3047,
                p,
                0.10,
                0.008,
                0.03,
                Some(0.90),
            );
            synthesize_harmonic_segment(
                &mut s,
                rate,
                0.10,
                1.55,
                493.8833,
                p,
                0.10,
                0.008,
                0.03,
                Some(0.88),
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "keyboards_&_free_reed_concert_grand_piano__lid_open_",
                samples: s,
            })
        }
        "solo_voice_formant_h2_over_h1" => {
            let rate = 44_100_u32;
            let mut s = vec![0.0_f32; (f64::from(rate) * 1.4) as usize];
            let p: &[(f64, f64)] = &[(1.0, 0.14), (2.0, 0.90), (3.0, 0.25), (4.0, 0.14)];
            synthesize_harmonic_segment(
                &mut s, rate, 0.10, 0.95, 535.0, p, 0.20, 0.025, 0.025, None,
            );
            // Quiet trailing micro-burst that must NOT become voiced.
            synthesize_harmonic_segment(
                &mut s,
                rate,
                1.18,
                1.23,
                420.0,
                &[(1.0, 1.0)],
                0.0007,
                0.002,
                0.002,
                None,
            );
            Ok(ProbeSpec {
                rate,
                catalog_source_id: "female_female_soprano_voice",
                samples: s,
            })
        }
        other => Err(format!("Unknown deterministic_probe_id '{other}'").into()),
    }
}

fn evaluate_probe_accuracy(
    probe_id: &str,
    notes: &[Note],
    voice_frames: Option<&[RepeatabilityVoiceFrame]>,
    orig: &[f32],
    dry: &[f32],
    rate: u32,
) -> (Vec<String>, String) {
    let mut failures = Vec::new();
    let summary = match probe_id {
        "bowed_violin_a4_and_fifth_overlap" => {
            let seg1 = notes.iter().any(|n| {
                n.start < 0.8
                    && note_median_hz(n).is_some_and(|hz| cents_error(hz, 440.0).abs() <= 20.0)
            });
            let seg2 = has_dual_voice_overlap(notes, 440.0, 659.2551, 1.4, 2.3);
            if !seg1 {
                failures.push("Segment 1 A4 (440 Hz) note missing or >20c off".into());
            }
            if !seg2 {
                failures.push("Segment 2 fifth overlap (440 + 659.26 Hz) incomplete".into());
            }
            format!(
                "seg1_a4_ok={seg1}, seg2_fifth_dual_ok={seg2}, notes={}",
                notes.len()
            )
        }
        "bowed_violin_e6_grain_and_fourth_overlap" => {
            let seg1 = notes.iter().any(|n| {
                n.start < 0.8
                    && note_median_hz(n).is_some_and(|hz| cents_error(hz, 638.0).abs() <= 20.0)
            });
            let seg2 = has_dual_voice_overlap(notes, 638.0, 850.67, 1.4, 2.3);
            if !seg1 {
                failures.push("Segment 1 Eb5 (638 Hz) note missing or >20c off".into());
            }
            if !seg2 {
                failures.push("Segment 2 fourth overlap (638 + 850.67 Hz) incomplete".into());
            }
            format!(
                "seg1_638_ok={seg1}, seg2_fourth_dual_ok={seg2}, notes={}",
                notes.len()
            )
        }
        "bowed_low_cello_and_contrabass_attack" => {
            let ok = notes.len() == 1
                && note_median_hz(&notes[0])
                    .is_some_and(|hz| cents_error(hz, 65.4064).abs() <= 20.0);
            if !ok {
                failures.push(format!(
                    "Expected 1 low cello C2 (65.41 Hz) note, got {} note(s)",
                    notes.len()
                ));
            }
            let med = notes.first().and_then(note_median_hz).unwrap_or(0.0);
            format!("notes={}, median_hz={med:.2}", notes.len())
        }
        "plucked_guitar_decay_and_fifth_overlap" => {
            let single_string = notes.iter().all(|n| n.string_id.unwrap_or(0) == 0);
            let hop = (0.040 * f64::from(rate)).round() as usize;
            let i_lo = (0.12 * f64::from(rate)).round() as usize;
            let i_hi = (1.35 * f64::from(rate)).round() as usize;
            let r = pearson_r(
                &rms_envelope(orig, i_lo, i_hi, hop),
                &rms_envelope(dry, i_lo, i_hi, hop),
            );
            if !single_string {
                failures.push("Single plucked string spawned extra string_id".into());
            }
            if !r.is_finite() || r < 0.90 {
                failures.push(format!("Plucked decay envelope correlation {r:.4} < 0.90"));
            }
            format!(
                "single_string={single_string}, env_r={r:.4}, notes={}",
                notes.len()
            )
        }
        "woodwind_breath_flute_and_weak_h1_reed" => {
            let ok = notes.len() == 1
                && note_median_hz(&notes[0]).is_some_and(|hz| cents_error(hz, 330.0).abs() <= 25.0);
            if !ok {
                failures.push(format!(
                    "Weak-H1 reed failed to lock 1 note near 330 Hz (got {} note(s))",
                    notes.len()
                ));
            }
            let med = notes.first().and_then(note_median_hz).unwrap_or(0.0);
            format!("notes={}, median_hz={med:.2}", notes.len())
        }
        "brass_quiet_pp_46hz_tuba" => {
            let ok = notes.len() == 1
                && note_median_hz(&notes[0])
                    .is_some_and(|hz| cents_error(hz, 46.2493).abs() <= 15.0)
                && (notes[0].start - 0.08).abs() <= 0.045;
            if !ok {
                failures.push(format!(
                    "Quiet pp F#1 tuba (46.25 Hz) check failed (notes={})",
                    notes.len()
                ));
            }
            let med = notes.first().and_then(note_median_hz).unwrap_or(0.0);
            let start = notes.first().map(|n| n.start).unwrap_or(0.0);
            format!(
                "notes={}, median_hz={med:.2}, onset_s={start:.3}",
                notes.len()
            )
        }
        "keyboard_piano_c2_and_e4_major_triad" => {
            let targets = [329.6276_f64, 415.3047_f64, 493.8833_f64];
            let found_count = targets
                .iter()
                .filter(|&&t| {
                    notes.iter().any(|n| {
                        note_median_hz(n).is_some_and(|hz| cents_error(hz, t).abs() <= 35.0)
                    })
                })
                .count();
            let subharm_ghost = notes
                .iter()
                .any(|n| note_median_hz(n).is_some_and(|hz| hz < 220.0));
            if found_count < 3 {
                failures.push(format!(
                    "Expected all 3 E4 major triad voices, found {found_count}/3"
                ));
            }
            if subharm_ghost {
                failures.push(
                    "Detected virtual subharmonic ghost below 220 Hz on E4 major triad".into(),
                );
            }
            format!(
                "triad_voices={found_count}/3, subharm_ghost={subharm_ghost}, notes={}",
                notes.len()
            )
        }
        "solo_voice_formant_h2_over_h1" => {
            let f0 = 535.0_f64;
            let Some(frames) = voice_frames else {
                failures.push("SoloVoice analysis produced no voice_track".into());
                return (failures, "voice_track=None".into());
            };
            let active: Vec<_> = frames
                .iter()
                .filter(|f| (0.18..0.87).contains(&f.time_s) && f.is_voiced)
                .collect();
            let bad_pitch = active
                .iter()
                .filter(|f| {
                    f.f0_hz
                        .is_none_or(|hz| cents_error(f64::from(hz), f0).abs() > 35.0)
                })
                .count();
            let tail_voiced = frames
                .iter()
                .filter(|f| f.time_s >= 1.14 && f.is_voiced)
                .count();
            if active.len() < 60 {
                failures.push(format!(
                    "Expected >=60 voiced soprano frames, got {}",
                    active.len()
                ));
            }
            if bad_pitch > 0 {
                failures.push(format!(
                    "{bad_pitch} voiced soprano frames deviated >35c from 535 Hz"
                ));
            }
            if tail_voiced > 0 {
                failures.push(format!(
                    "Ultra-quiet trailing burst stayed voiced ({tail_voiced} frames)"
                ));
            }
            format!(
                "voiced_active={}, bad_pitch={bad_pitch}, tail_voiced={tail_voiced}",
                active.len()
            )
        }
        other => {
            failures.push(format!("No accuracy verifier defined for probe '{other}'"));
            "unverified".into()
        }
    };
    (failures, summary)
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
    let mut map = BTreeMap::new();
    let mut stack = vec![corpus_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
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
        let actual = sha256_file_if_exists(Path::new(&cref.path))?;
        let status = match actual.as_deref() {
            Some(a) if a == cref.sha256 => "PASS",
            Some(_) => {
                contracts_ok = false;
                "FAIL"
            }
            None => "MISSING",
        };
        contract_checks.push(ContractCheckResult {
            name: name.clone(),
            path: cref.path.clone(),
            expected_sha256: cref.sha256.clone(),
            actual_sha256: actual,
            status: status.into(),
        });
    }

    let current_source_manifest_sha256 =
        sha256_file_if_exists(Path::new("vectracraft-mono/SOURCE-SHA256.json"))?;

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
        let report_actual = sha256_file_if_exists(Path::new(&slot.report_path))?;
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

        let slot_ok = report_integrity != "FAIL"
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
mod tests {
    use super::*;

    struct NoopBackend;

    impl RepeatabilityBackend for NoopBackend {
        fn run_determinism_triple(
            &self,
            _samples: &[f32],
            _rate: u32,
            _source: &SourceEntry,
        ) -> Result<DeterminismTripleResult> {
            Err("NoopBackend does not execute Stage-1 synthesis".into())
        }

        fn read_mono_wav(&self, _path: &Path) -> Result<(u32, Vec<f32>)> {
            Err("NoopBackend does not read WAVs".into())
        }

        fn write_dry_wav_sha256(
            &self,
            _path: &Path,
            _rate: u32,
            _samples: &[f32],
        ) -> Result<String> {
            Err("NoopBackend does not write WAVs".into())
        }
    }

    fn workspace_manifest_path() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vectracraft-mono/source-qualification/baseline-repeatability-v1.json")
    }

    #[test]
    fn manifest_loads_eight_verified_slots_and_separates_pending_s6() {
        let m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
        assert_eq!(m.verified_slot_count, 8);
        assert_eq!(m.verified_fixture_count, 40);
        assert_eq!(m.verified_passed_fixture_count, 40);
        assert_eq!(m.slots.len(), 8);
        assert_eq!(m.pending_slots.len(), 1);
        assert_eq!(m.pending_slots[0].slot_id, "CSB-S6-ROOM-MIKED-TEMPLATE");
        assert_eq!(m.pending_slots[0].status, "pending_not_verified");
        assert_eq!(m.pending_slots[0].verification_status, "NOT_RUN");
    }

    #[test]
    fn manifest_validator_rejects_pending_slot_claiming_pass() {
        let mut m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
        m.pending_slots[0].verification_status = "PASS".into();
        let err = validate_manifest(&m).expect_err("pending PASS must be rejected");
        assert!(err.to_string().contains("must not claim PASS"));
    }

    #[test]
    fn unknown_slot_returns_clear_error() {
        let err = run_repeat_baseline_with_backend(
            &workspace_manifest_path(),
            "NO-SUCH-SLOT",
            None,
            &NoopBackend,
        )
        .expect_err("unknown slot must fail");
        assert!(err.to_string().contains("Unknown baseline slot"));
    }

    #[test]
    fn pending_s6_slot_reports_not_run_and_never_passes() {
        let rep = run_repeat_baseline_with_backend(
            &workspace_manifest_path(),
            "CSB-S6-ROOM-MIKED-TEMPLATE",
            None,
            &NoopBackend,
        )
        .expect("pending slot report");
        assert_eq!(rep.overall_status, "NOT_RUN");
        assert_eq!(rep.verified_slots_checked, 0);
        assert_eq!(rep.pending_slots_reported, 1);
        assert_eq!(rep.slot_results[0].overall_status, "NOT_RUN");
    }

    #[test]
    fn all_eight_deterministic_probes_synthesize_finite_non_silent_audio() {
        let m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
        for slot in &m.slots {
            let probe = build_probe(&slot.deterministic_probe_id)
                .unwrap_or_else(|e| panic!("probe {} failed: {e}", slot.deterministic_probe_id));
            assert!(probe.rate >= 16_000);
            assert!(!probe.samples.is_empty());
            assert!(probe.samples.iter().all(|v| v.is_finite()));
            let peak = probe
                .samples
                .iter()
                .fold(0.0_f32, |acc, &v| acc.max(v.abs()));
            assert!(
                peak > 1.0e-4,
                "probe {} was silent",
                slot.deterministic_probe_id
            );
            let _ = catalog_source_by_id(probe.catalog_source_id)
                .expect("catalog source id must resolve");
        }
    }

    #[test]
    fn adversarial_baseline_repeatability_guards_nan_cents_pearson_and_manifest_overflow() {
        // 1. cents_error(NaN, 535.0) must return +Inf (not NaN) so `abs() > 35.0` never silently passes
        let c_nan = cents_error(f64::NAN, 535.0);
        assert!(
            c_nan.is_infinite() && c_nan.is_sign_positive(),
            "cents_error(NaN, 535.0) must be +Inf, got {c_nan}"
        );
        assert!(c_nan.abs() > 35.0);

        // 2. pearson_r must never return NaN on non-finite inputs
        let r_nan = pearson_r(&[f64::NAN, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        assert!(
            r_nan.is_finite() && r_nan < 0.90,
            "pearson_r leaked {r_nan}"
        );

        // 3. validate_manifest must reject passed_fixture_count > fixture_count and usize overflow
        let mut m = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
        m.slots[0].passed_fixture_count = m.slots[0].fixture_count + 1;
        assert!(
            validate_manifest(&m).is_err(),
            "passed_fixture_count > fixture_count must be rejected"
        );

        let mut m_ovf = load_manifest(&workspace_manifest_path()).expect("valid baseline manifest");
        m_ovf.slots[0].fixture_count = usize::MAX;
        m_ovf.slots[0].passed_fixture_count = usize::MAX;
        assert!(
            validate_manifest(&m_ovf).is_err(),
            "usize::MAX fixture_count overflow must be rejected"
        );

        // 4. rms_envelope with hop == 0 must return empty immediately without looping forever
        assert!(rms_envelope(&[0.25_f32; 32], 0, 32, 0).is_empty());
        let env_clean = rms_envelope(&[f32::NAN, 0.5, f32::INFINITY, -0.5], 0, 4, 2);
        assert_eq!(env_clean.len(), 2);
        assert!(env_clean.iter().all(|v| v.is_finite() && *v >= 0.0));
    }
}
