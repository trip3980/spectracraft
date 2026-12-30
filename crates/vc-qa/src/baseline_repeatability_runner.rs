// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Baseline Repeatability Tier-2 & Two-Tier Slot Runner Spoke (`<= 24 KiB` Cartridge).

use super::*;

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
    let repo_root_hint = manifest_path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent);
    let resolve_hash = |rel_str: &str| -> Result<Option<String>> {
        let direct = Path::new(rel_str);
        if let Some(h) = sha256_file_if_exists(direct)? {
            return Ok(Some(h));
        }
        if let Some(root) = repo_root_hint {
            return sha256_file_if_exists(&root.join(rel_str));
        }
        Ok(None)
    };

    for (name, cref) in &manifest.frozen_contracts {
        let actual = resolve_hash(&cref.path)?;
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

    let current_source_manifest_sha256 = resolve_hash("vectracraft-mono/SOURCE-SHA256.json")?;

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
        let report_actual = resolve_hash(&slot.report_path)?;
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
