// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use vectracraft_mono::{qa, studio_catalog, Result};

const MAX_QA_JSON_BYTES: usize = 16 * 1024 * 1024;

fn read_bounded_json_bytes(path: &Path) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(format!("Path '{}' is not a regular file", path.display()).into());
    }
    if meta.len() > MAX_QA_JSON_BYTES as u64 {
        return Err(format!(
            "JSON file '{}' ({} bytes) exceeds 16 MiB limit",
            path.display(),
            meta.len()
        )
        .into());
    }
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(MAX_QA_JSON_BYTES));
    file.take((MAX_QA_JSON_BYTES as u64).saturating_add(1))
        .read_to_end(&mut buf)?;
    if buf.len() > MAX_QA_JSON_BYTES {
        return Err(format!(
            "JSON file '{}' exceeded 16 MiB limit while reading",
            path.display()
        )
        .into());
    }
    Ok(buf)
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path: PathBuf = parent.join(format!(".{stem}.{}.{nanos}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn print_json(value: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

mod blind_replay;
mod studio_cmds;
use self::blind_replay::verify_blind_bundle_replay_cmd;
use self::studio_cmds::*;

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["guitar-boundaries",root] => {let result=qa::guitar_boundaries(Path::new(root))?;print_json(&result)?;if result["passed"]!=true{return Err("Archived boundary parity failed".into());}Ok(())}
        ["guitar-legacy",root] => print_json(&qa::guitar_legacy(Path::new(root))?),
        ["guitar-verify",input,out] => print_json(&qa::guitar_verify(Path::new(input),Path::new(out))?),
        ["guitar-verify",input,out,source_idx] => print_json(&qa::verify_for_source(Path::new(input),Path::new(out),Some(source_idx.parse()?))?),
        ["analyze-source-cues",input,source_idx,out_cues] => print_json(&qa::analyze_for_source_wav(Path::new(input),source_idx.parse()?,Path::new(out_cues),None)?),
        ["analyze-source-cues",input,source_idx,out_cues,reuse_guitar] => print_json(&qa::analyze_for_source_wav(Path::new(input),source_idx.parse()?,Path::new(out_cues),Some(Path::new(reuse_guitar)))?),
        ["guitar-variants",input,cues,out,selection] => print_json(&qa::export_guitar_variants(Path::new(input),Path::new(cues),Path::new(out),selection,vectracraft_mono::capture::DryReviewStatus::NotReviewed)?),
        ["guitar-variants",input,cues,out,selection,"--human-approved"] => print_json(&qa::export_guitar_variants(Path::new(input),Path::new(cues),Path::new(out),selection,vectracraft_mono::capture::DryReviewStatus::ApprovedByHuman)?),
        ["guitar-pitch-check",reference,candidate,start_s,end_s] => print_json(&qa::guitar_pitch_check(Path::new(reference),Path::new(candidate),start_s.parse()?,end_s.parse()?)?),
        ["cue-passes",input,out] => print_json(&qa::cue_passes(Path::new(input),Path::new(out))?),
        ["verify-corpus",prior,independent,six] => {
            let load=|path:&str|->Result<serde_json::Value>{Ok(serde_json::from_reader(std::fs::File::open(path)?)?)};
            let result=vectracraft_mono::metrics::verify_corpus_reports(&load(prior)?,&load(independent)?,&load(six)?)?;
            print_json(&result)?;if result["passed"]!=true{return Err("Frozen corpus acceptance failed".into());}Ok(())
        }
        ["verify-flute",input] => {
            let report=serde_json::from_reader(std::fs::File::open(input)?)?;
            let result=vectracraft_mono::metrics::verify_flute_report(&report)?;
            print_json(&result)?;if result["passed"]!=true{return Err("Frozen flute acceptance failed".into());}Ok(())
        }
        ["flute-layers",input] => print_json(&qa::flute_layers(Path::new(input))?),
        ["faint-export",input,out] => print_json(&qa::faint_export(Path::new(input),Path::new(out))?),
        ["cutoff-export",input,out] => print_json(&qa::cutoff_export(Path::new(input),Path::new(out))?),
        ["flute-faint",input] => {let r=qa::flute_faint(Path::new(input))?;print_json(&r)?;if r["passed"]!=true{return Err("Frozen faint-ridge acceptance failed".into());}Ok(())},
        ["flute-cutoffs",input] => print_json(&qa::flute_cutoffs(Path::new(input))?),
        ["flute-trace",input] => print_json(&qa::flute_trace(Path::new(input))?),
        ["gesture",input,out] => print_json(&qa::gesture(Path::new(input),Path::new(out))?),
        ["accent-figure",input,out] => print_json(&vectracraft_mono::figures::accent(Path::new(input),Path::new(out))?),
        #[cfg(feature="bench")]
        ["reference-match",input,out] => print_json(&vectracraft_mono::room_bench::reference_match(Path::new(input),Path::new(out))?),
        #[cfg(feature="bench")]
        ["response-figure",out] => vectracraft_mono::room_bench::response_figure(Path::new(out)),
        #[cfg(feature="bench")]
        ["reference-figures",input,out] => vectracraft_mono::room_bench::reference_figures(Path::new(input),Path::new(out)),
        #[cfg(feature="bench")]
        ["capture-figures",root] => print_json(&vectracraft_mono::room_bench::capture_figures(Path::new(root))?),
        #[cfg(feature="bench")]
        ["capture-experiments",input,out] => print_json(&vectracraft_mono::room_bench::capture_experiments(Path::new(input),Path::new(out))?),
        #[cfg(feature="bench")]
        ["masked-holdout",root] => print_json(&vectracraft_mono::bench::masked_holdout(Path::new(root))?),
        #[cfg(feature="bench")]
        ["smoke-export",root,out] => print_json(&vectracraft_mono::bench::smoke_export(Path::new(root),Path::new(out))?),
        #[cfg(feature="bench")]
        ["smoke",root] => print_json(&vectracraft_mono::bench::smoke(Path::new(root))?),
        #[cfg(feature="bench")]
        ["round2",root] => print_json(&vectracraft_mono::bench::round2(Path::new(root))?),
        #[cfg(feature="bench")]
        ["sampler-run",root,out,mode] => print_json(&vectracraft_mono::bench::sampler_run(Path::new(root),Path::new(out),mode)?),
        #[cfg(feature="bench")]
        ["round3",root] => print_json(&vectracraft_mono::bench::round3(Path::new(root))?),
        #[cfg(feature="bench")]
        ["six-samples",root] => print_json(&vectracraft_mono::bench::six_samples(Path::new(root))?),
        #[cfg(feature="bench")]
        ["independent",root] => print_json(&vectracraft_mono::bench::independent(Path::new(root))?),
        ["gap-corpus", input] => print_json(&qa::gap_corpus(Path::new(input))?),
        ["gap-grid", input] => gap_grid(Path::new(input)),
        ["engineering", input] => print_json(&qa::engineering_checks(Path::new(input))?),
        ["preflight", root] => preflight(Path::new(root)),
        ["preflight", root, platform, desktop, advisories] => {
            let desktop_flag = match *desktop {
                "desktop" => true,
                "no-desktop" | "core" | "none" | "false" | "-" => false,
                other => {
                    return Err(format!(
                        "Invalid preflight desktop mode '{other}'; expected 'desktop' or 'no-desktop'"
                    )
                    .into());
                }
            };
            let advisories_flag = match *advisories {
                "advisories" => true,
                "no-advisories" | "none" | "false" | "-" => false,
                other => {
                    return Err(format!(
                        "Invalid preflight advisories mode '{other}'; expected 'advisories' or 'no-advisories'"
                    )
                    .into());
                }
            };
            let r = vectracraft_mono::preflight::check(
                Path::new(root),
                platform,
                desktop_flag,
                advisories_flag,
            )?;
            print_json(&r)?;
            if r["passed"] != true {
                return Err("Requested preflight gates did not pass".into());
            }
            Ok(())
        },
        ["six-note", out] => fixture(Path::new(out)),
        ["audit-migration", retired, active] => {
            print_json(&vectracraft_mono::migration::audit(Path::new(retired), Path::new(active))?)
        }
        ["compare-pcm", left, right] => {
            let (a, x) = qa::read_audio(Path::new(left))?;
            let (b, y) = qa::read_audio(Path::new(right))?;
            if a != b || x != y { return Err("WAV spec or decoded PCM differs".into()); }
            println!("Identical WAV spec and decoded PCM: {} samples", x.len());
            Ok(())
        }
        ["source-inventory",root] => print_json(&vectracraft_mono::migration::source_inventory(Path::new(root))?),
        ["verify-source",root,manifest] => {let expected:serde_json::Value=serde_json::from_reader(std::fs::File::open(manifest)?)?;let actual=vectracraft_mono::migration::source_inventory(Path::new(root))?;if actual!=expected{return Err("Source bundle fingerprints differ".into());}println!("All source fingerprints match");Ok(())},
        ["hash", input] => {
            let hash = vectracraft_mono::digest::sha256(&std::fs::read(input)?);
            println!("{hash}  {input}");
            Ok(())
        }
        ["stereo", input] => {
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 2 { return Err("Expected stereo WAV".into()); }
            print_json(&qa::stereo(&samples)?)
        }
        ["studio-catalogs"] => studio_catalogs(),
        ["studio-analysis", cfg] => studio_analysis(Path::new(cfg)),
        ["studio-capture", input, cfg, out] => {
            studio_capture(Path::new(input), Path::new(cfg), Path::new(out))
        }
        ["studio-prompt-render", cues, cfg, out] => {
            studio_prompt_render(Path::new(cues), Path::new(cfg), Path::new(out))
        }
        ["render-dry-source", cues, source_idx, out] => {
            render_dry_source(Path::new(cues), source_idx.parse()?, Path::new(out), None)
        }
        ["render-dry-source", cues, source_idx, out, voicing_cfg] => render_dry_source(
            Path::new(cues),
            source_idx.parse()?,
            Path::new(out),
            Some(Path::new(voicing_cfg)),
        ),
        ["inspect-cues", cues] => print_json(&qa::inspect_cues_file(Path::new(cues))?),
        ["render-patched-cues", in_cues, patches, out_cues, out_dry, source_idx, voicing_cfg] => {
            let src_opt = if *source_idx == "-" {
                None
            } else {
                Some(source_idx.parse()?)
            };
            let voicing_opt = if *voicing_cfg == "-" {
                None
            } else {
                Some(Path::new(voicing_cfg))
            };
            print_json(&qa::render_patched_cues_wav(
                Path::new(in_cues),
                Path::new(patches),
                Path::new(out_cues),
                Path::new(out_dry),
                src_opt,
                voicing_opt,
            )?)
        }
        ["dry-region-edit", cues, dry, cfg, out_edited, out_before, out_after] => dry_region_edit(
            Path::new(cues),
            Path::new(dry),
            Path::new(cfg),
            Path::new(out_edited),
            Path::new(out_before),
            Path::new(out_after),
        ),
        ["pipeline-render", dry, cfg, out] => {
            pipeline_render(Path::new(dry), Path::new(cfg), Path::new(out))
        }
        ["technical-report", before_wav, after_wav, out_json] => technical_report_cmd(
            Path::new(before_wav),
            Path::new(after_wav),
            Path::new(out_json),
            "VectraCraft Session",
            "5-Stage Pipeline",
        ),
        ["technical-report", before_wav, after_wav, out_json, title, pipeline_label] => {
            technical_report_cmd(
                Path::new(before_wav),
                Path::new(after_wav),
                Path::new(out_json),
                title,
                pipeline_label,
            )
        }
        ["export-report", report_json, out_path, format] => {
            export_report_cmd(Path::new(report_json), Path::new(out_path), format)
        }
        ["export-daw", target, dry_wav, final_wav, out_dir] => export_daw_cmd(
            target,
            Path::new(dry_wav),
            Path::new(final_wav),
            Path::new(out_dir),
            None,
            "VectraCraft Session",
            "24",
            None,
        ),
        ["export-daw", target, dry_wav, final_wav, out_dir, cues_json, title, bit_depth] => {
            let cues_opt = if *cues_json == "-" {
                None
            } else {
                Some(Path::new(cues_json))
            };
            export_daw_cmd(
                target,
                Path::new(dry_wav),
                Path::new(final_wav),
                Path::new(out_dir),
                cues_opt,
                title,
                bit_depth,
                None,
            )
        }
        ["export-daw", target, dry_wav, final_wav, out_dir, cues_json, title, bit_depth, engine_state_json] => {
            let cues_opt = if *cues_json == "-" {
                None
            } else {
                Some(Path::new(cues_json))
            };
            let state_opt = if *engine_state_json == "-" {
                None
            } else {
                Some(Path::new(engine_state_json))
            };
            export_daw_cmd(
                target,
                Path::new(dry_wav),
                Path::new(final_wav),
                Path::new(out_dir),
                cues_opt,
                title,
                bit_depth,
                state_opt,
            )
        }
        ["check-craft-libs"] => {
            print_json(&vectracraft_mono::report_export::check_craft_libs_status(false))
        }
        ["check-craft-libs", "--online"] => {
            print_json(&vectracraft_mono::report_export::check_craft_libs_status(true))
        }
        ["settings-get"] => {
            print_json(&vectracraft_mono::settings_store::load_settings(None))
        }
        ["settings-set", json_path] => {
            let next: vectracraft_mono::settings_store::VectraCraftSettings =
                serde_json::from_reader(std::fs::File::open(Path::new(json_path))?)?;
            print_json(&vectracraft_mono::settings_store::save_settings(None, next)?)
        }
        ["settings-reset"] => {
            print_json(&vectracraft_mono::settings_store::reset_settings(None)?)
        }
        ["update-check", root] => {
            print_json(&vectracraft_mono::update_manager::run_update_check(
                Path::new(root),
                None,
                false,
            ))
        }
        ["update-check", root, "--online"] => {
            print_json(&vectracraft_mono::update_manager::run_update_check(
                Path::new(root),
                None,
                true,
            ))
        }
        ["update-action", root, "not_now", notice_id] => {
            let _ = root;
            let nid = if *notice_id == "-" { "" } else { *notice_id };
            print_json(&vectracraft_mono::update_manager::apply_not_now(
                None, nid,
            )?)
        }
        ["update-action", root, "download_later", target] => {
            let tgt = if *target == "-" { None } else { Some(*target) };
            print_json(&vectracraft_mono::update_manager::apply_download_later(
                Path::new(root),
                None,
                tgt,
            )?)
        }
        ["update-action", root, "update_now", target] => {
            let tgt = if *target == "-" { None } else { Some(*target) };
            print_json(&vectracraft_mono::update_manager::apply_update_now(
                Path::new(root),
                None,
                tgt,
            )?)
        }
        ["reference-shape", input, cues] => {
            reference_shape(Path::new(input), Path::new(cues), None)
        }
        ["reference-shape", input, cues, source_idx] => {
            reference_shape(Path::new(input), Path::new(cues), Some(source_idx.parse()?))
        }
        ["qualify-sources", manifest, criteria, out_dir] => {
            let report = vectracraft_mono::source_qualification::run_qualification_campaign(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                None,
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification did not pass all required automated cases (pass={}, fail={}, blocked={}, not_run={})",
                    report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["qualify-sources", manifest, criteria, out_dir, "--pitch-placement", mode_str] => {
            let mode = parse_pitch_placement_mode(mode_str)?;
            let report = vectracraft_mono::source_qualification::run_qualification_campaign_with_options(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                None,
                vectracraft_mono::source_qualification::ScorerVersion::V2_1PitchCoverage,
                mode,
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification (--pitch-placement {}) did not pass all required automated cases (pass={}, fail={}, blocked={}, not_run={})",
                    mode.as_str(), report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["qualify-sources", manifest, criteria, out_dir, "--case", case_id] => {
            let report = vectracraft_mono::source_qualification::run_qualification_campaign(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                Some(case_id),
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification case '{case_id}' did not pass (pass={}, fail={}, blocked={}, not_run={})",
                    report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["qualify-sources", manifest, criteria, out_dir, "--case", case_id, "--pitch-placement", mode_str] => {
            let mode = parse_pitch_placement_mode(mode_str)?;
            let report = vectracraft_mono::source_qualification::run_qualification_campaign_with_options(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
                Some(case_id),
                vectracraft_mono::source_qualification::ScorerVersion::V2_1PitchCoverage,
                mode,
            )?;
            print_json(&report)?;
            if !report.all_required_automated_passed {
                return Err(format!(
                    "Source qualification case '{case_id}' (--pitch-placement {}) did not pass (pass={}, fail={}, blocked={}, not_run={})",
                    mode.as_str(), report.pass_count, report.fail_count, report.blocked_count, report.not_run_count
                )
                .into());
            }
            Ok(())
        }
        ["generate-coverage-matrix", manifest, out_matrix] => {
            print_json(&vectracraft_mono::source_qualification::generate_coverage_matrix_file(
                Path::new(manifest),
                Path::new(out_matrix),
            )?)
        }
        ["compare-scorer-baselines", manifest, criteria, out_json] => print_json(
            &vectracraft_mono::source_qualification::run_identical_scorer_baseline_attribution(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_json),
            )?,
        ),
        ["compare-historical-dirs", manifest, criteria, rest @ ..] if rest.len() >= 2 => {
            let out_json = rest[rest.len() - 1];
            let mut labeled_dirs = Vec::with_capacity(rest.len() - 1);
            let mut seen_labels = HashSet::new();
            for spec in &rest[..rest.len() - 1] {
                let Some((label, dir_str)) = spec.split_once('=') else {
                    return Err(format!(
                        "Invalid historical revision spec '{spec}'; expected LABEL=CASES_DIR"
                    )
                    .into());
                };
                if label.trim().is_empty() || dir_str.trim().is_empty() {
                    return Err(format!(
                        "Invalid historical revision spec '{spec}'; LABEL and CASES_DIR must be non-empty"
                    )
                    .into());
                }
                if !seen_labels.insert(label.to_string()) {
                    return Err(format!(
                        "Duplicate historical revision label '{label}'"
                    )
                    .into());
                }
                labeled_dirs.push((label.to_string(), std::path::PathBuf::from(dir_str)));
            }
            print_json(
                &vectracraft_mono::source_qualification::evaluate_verified_historical_artifact_dirs(
                    Path::new(manifest),
                    Path::new(criteria),
                    &labeled_dirs,
                    Path::new(out_json),
                )?,
            )
        }
        ["package-qualification-evidence", manifest, criteria, out_dir] => print_json(
            &vectracraft_mono::source_qualification::package_qualification_evidence(
                Path::new(manifest),
                Path::new(criteria),
                Path::new(out_dir),
            )?,
        ),
        ["package-qualification-evidence", manifest, criteria, out_dir, "--pitch-placement", mode_str] => {
            let mode = parse_pitch_placement_mode(mode_str)?;
            print_json(
                &vectracraft_mono::source_qualification::package_qualification_evidence_with_placement(
                    Path::new(manifest),
                    Path::new(criteria),
                    Path::new(out_dir),
                    mode,
                )?,
            )
        }
        ["measure", input] => {
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            let sha = vectracraft_mono::app_session::sha256_f32_slice(&samples);
            let report = vectracraft_mono::metrics::compute_artifact_measurement(
                0,
                sha,
                &samples,
                spec.channels,
                spec.sample_rate,
            )?;
            print_json(&report)
        }
        ["spectrogram", input, out] => {
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 1 {
                return Err("Expected mono WAV; channel folding must be explicit".into());
            }
            qa::write_new(Path::new(out), qa::spectrogram_svg(&samples, spec.sample_rate)?.as_bytes())
        }
        ["repeat-baseline", rest @ ..] => {
            let mut slot: Option<String> = None;
            let mut manifest_path = std::path::PathBuf::from(
                vectracraft_mono::baseline_repeatability::DEFAULT_MANIFEST_PATH,
            );
            let mut corpus_dir: Option<std::path::PathBuf> = None;
            let mut json_out: Option<std::path::PathBuf> = None;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--slot" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --slot".into());
                        };
                        slot = Some((*v).to_string());
                        i += 2;
                    }
                    "--manifest" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --manifest".into());
                        };
                        manifest_path = std::path::PathBuf::from(*v);
                        i += 2;
                    }
                    "--corpus-dir" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --corpus-dir".into());
                        };
                        corpus_dir = Some(std::path::PathBuf::from(*v));
                        i += 2;
                    }
                    "--json-out" => {
                        let Some(v) = rest.get(i + 1) else {
                            return Err("Missing value after --json-out".into());
                        };
                        json_out = Some(std::path::PathBuf::from(*v));
                        i += 2;
                    }
                    other => {
                        return Err(format!(
                            "Unknown repeat-baseline flag '{other}'; expected --slot <SLOT|all> [--manifest PATH] [--corpus-dir DIR] [--json-out PATH]"
                        )
                        .into());
                    }
                }
            }
            let Some(slot_id) = slot else {
                return Err(
                    "repeat-baseline requires --slot <SLOT|all>".into(),
                );
            };
            let report = vectracraft_mono::baseline_repeatability::run_repeat_baseline(
                &manifest_path,
                &slot_id,
                corpus_dir.as_deref(),
            )?;
            if let Some(out_path) = json_out {
                let bytes = serde_json::to_vec_pretty(&report)?;
                qa::write_new(&out_path, &bytes)?;
            }
            print_json(&report)?;
            if report.overall_status == "FAIL" {
                return Err(format!(
                    "Baseline repeatability FAILED for slot '{slot_id}' (passed={}/{}, failed={})",
                    report.verified_slots_passed,
                    report.verified_slots_checked,
                    report.verified_slots_failed
                )
                .into());
            }
            Ok(())
        }
        ["measured-harmonics", "analyze-render", input, out_cues, out_wav, rest @ ..] => {
            let mut start_s: Option<f64> = None;
            let mut end_s: Option<f64> = None;
            let mut f0_hz: Option<f64> = None;
            let mut cfg = vectracraft_mono::measured_harmonics::DynamicAnalysisConfig::default();
            let mut enable_texture = true;
            let mut force_static = false;
            let mut compact_json = false;
            let mut gain_scale = 1.0_f64;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--start" => {
                        start_s = Some(rest.get(i + 1).ok_or("Missing --start value")?.parse()?);
                        i += 2;
                    }
                    "--end" => {
                        end_s = Some(rest.get(i + 1).ok_or("Missing --end value")?.parse()?);
                        i += 2;
                    }
                    "--f0" => {
                        f0_hz = Some(rest.get(i + 1).ok_or("Missing --f0 value")?.parse()?);
                        i += 2;
                    }
                    "--hop-s" => {
                        cfg.hop_s = rest.get(i + 1).ok_or("Missing --hop-s value")?.parse()?;
                        i += 2;
                    }
                    "--inharmonicity" => {
                        let raw = rest.get(i + 1).ok_or("Missing --inharmonicity value")?;
                        cfg.inharmonicity_b = raw.parse()?;
                        i += 2;
                    }
                    "--noise-bands" => {
                        let raw = rest.get(i + 1).ok_or("Missing --noise-bands value")?;
                        cfg.noise_bands = raw.parse()?;
                        i += 2;
                    }
                    "--max-harmonics" => {
                        let raw = rest.get(i + 1).ok_or("Missing --max-harmonics value")?;
                        cfg.max_harmonics = raw.parse()?;
                        i += 2;
                    }
                    "--auto-inharmonicity" => {
                        cfg.auto_inharmonicity = true;
                        i += 1;
                    }
                    "--gate-quiet-noise" => {
                        cfg.gate_quiet_noise = true;
                        i += 1;
                    }
                    "--compact" => {
                        compact_json = true;
                        i += 1;
                    }
                    "--seed" => {
                        cfg.seed = rest.get(i + 1).ok_or("Missing --seed value")?.parse()?;
                        i += 2;
                    }
                    "--gain-scale" => {
                        gain_scale = rest.get(i + 1).ok_or("Missing --gain-scale value")?.parse()?;
                        i += 2;
                    }
                    "--no-texture" => {
                        enable_texture = false;
                        i += 1;
                    }
                    "--static-harmonics" => {
                        force_static = true;
                        i += 1;
                    }
                    "--adaptive-window" => {
                        cfg.adaptive_window = true;
                        i += 1;
                    }
                    "--follow-pitch" => {
                        cfg.follow_pitch = true;
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown measured-harmonics flag '{other}'").into());
                    }
                }
            }
            if !gain_scale.is_finite() || gain_scale < 0.0 {
                return Err(format!(
                    "Invalid --gain-scale value '{gain_scale}'; must be finite and >= 0"
                )
                .into());
            }
            if !cfg.hop_s.is_finite() || cfg.hop_s <= 0.0 {
                return Err(format!(
                    "Invalid --hop-s value '{}'; must be finite and > 0",
                    cfg.hop_s
                )
                .into());
            }
            if !cfg.inharmonicity_b.is_finite() || cfg.inharmonicity_b < 0.0 {
                return Err(format!(
                    "Invalid --inharmonicity value '{}'; must be finite and >= 0",
                    cfg.inharmonicity_b
                )
                .into());
            }
            if cfg.noise_bands != 4 && !(8..=32).contains(&cfg.noise_bands) {
                return Err(format!(
                    "noise_bands must be 4 or in 8..=32, got {}",
                    cfg.noise_bands
                )
                .into());
            }
            if cfg.max_harmonics == 0 || cfg.max_harmonics > 64 {
                return Err(format!(
                    "max_harmonics must be in 1..=64, got {}",
                    cfg.max_harmonics
                )
                .into());
            }
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 1 {
                return Err("Expected mono WAV for measured-harmonics".into());
            }
            let dur_s = samples.len() as f64 / f64::from(spec.sample_rate);
            let s0 = start_s.unwrap_or(0.0);
            let s1 = end_s.unwrap_or(dur_s);
            let f0 = f0_hz.ok_or("measured-harmonics analyze-render requires --f0 HZ")?;

            let t0 = std::time::Instant::now();
            let profile = vectracraft_mono::measured_harmonics::analyze_dynamic_performance_cues(
                &samples,
                spec.sample_rate,
                f0,
                s0,
                s1,
                &cfg,
            )?;
            let analysis_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let cues_bytes = if compact_json {
                serde_json::to_vec(&profile)?
            } else {
                serde_json::to_vec_pretty(&profile)?
            };
            qa::write_new(Path::new(out_cues), &cues_bytes)?;

            let t1 = std::time::Instant::now();
            let rendered = vectracraft_mono::measured_harmonics::render_dynamic_performance(
                &profile,
                samples.len(),
                enable_texture,
                force_static,
                gain_scale,
            )?;
            let synthesis_ms = t1.elapsed().as_secs_f64() * 1000.0;
            vectracraft_mono::write_wav(spec.sample_rate, &rendered, Path::new(out_wav))?;
            let out_sha = vectracraft_mono::app_session::sha256_f32_slice(&rendered);

            print_json(&serde_json::json!({
                "status": "OK",
                "sample_rate": spec.sample_rate,
                "duration_s": dur_s,
                "frames": profile.frames.len(),
                "analysis_window_samples": profile.analysis_window_samples,
                "window_periods_used": profile.window_periods_used,
                "inharmonicity_b": profile.inharmonicity_b,
                "noise_bands": cfg.noise_bands,
                "max_harmonics": profile.max_harmonics,
                "excitation_regime": profile.excitation_regime,
                "interior_drop_db": profile.interior_drop_db,
                "analysis_ms": analysis_ms,
                "synthesis_ms": synthesis_ms,
                "rtf_total": (analysis_ms + synthesis_ms) / 1000.0 / dur_s.max(1e-6),
                "cues_json_bytes": cues_bytes.len(),
                "output_sha256": out_sha,
            }))
        }
        ["measured-harmonics", "auto-reconstruct", input, out_cues, out_wav, rest @ ..] => {
            let mut cfg = vectracraft_mono::measured_harmonics::DynamicAnalysisConfig {
                adaptive_window: true,
                follow_pitch: true,
                noise_bands: 16,
                auto_inharmonicity: true,
                gate_quiet_noise: true,
                max_harmonics: 32,
                ..Default::default()
            };
            let mut enable_texture = true;
            let mut compact_json = true;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--hop-s" => {
                        cfg.hop_s = rest.get(i + 1).ok_or("Missing --hop-s value")?.parse()?;
                        i += 2;
                    }
                    "--noise-bands" => {
                        let raw = rest.get(i + 1).ok_or("Missing --noise-bands value")?;
                        cfg.noise_bands = raw.parse()?;
                        i += 2;
                    }
                    "--max-harmonics" => {
                        let raw = rest.get(i + 1).ok_or("Missing --max-harmonics value")?;
                        cfg.max_harmonics = raw.parse()?;
                        i += 2;
                    }
                    "--no-auto-inharmonicity" => {
                        cfg.auto_inharmonicity = false;
                        i += 1;
                    }
                    "--no-gate-quiet-noise" => {
                        cfg.gate_quiet_noise = false;
                        i += 1;
                    }
                    "--no-texture" => {
                        enable_texture = false;
                        i += 1;
                    }
                    "--pretty" => {
                        compact_json = false;
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown auto-reconstruct flag '{other}'").into());
                    }
                }
            }
            if !cfg.hop_s.is_finite() || cfg.hop_s <= 0.0 {
                return Err(format!(
                    "Invalid --hop-s value '{}'; must be finite and > 0",
                    cfg.hop_s
                )
                .into());
            }
            if cfg.noise_bands != 4 && !(8..=32).contains(&cfg.noise_bands) {
                return Err(format!(
                    "noise_bands must be 4 or in 8..=32, got {}",
                    cfg.noise_bands
                )
                .into());
            }
            if cfg.max_harmonics == 0 || cfg.max_harmonics > 64 {
                return Err(format!(
                    "max_harmonics must be in 1..=64, got {}",
                    cfg.max_harmonics
                )
                .into());
            }
            let (spec, samples) = qa::read_audio(Path::new(input))?;
            if spec.channels != 1 {
                return Err("Expected mono WAV for auto-reconstruct".into());
            }
            let dur_s = samples.len() as f64 / f64::from(spec.sample_rate);
            let t0 = std::time::Instant::now();
            let discovered = vectracraft_mono::measured_harmonics::detect_autonomous_events(
                &samples,
                spec.sample_rate,
            );
            let mut events = Vec::new();
            for (s0, s1, f0_est) in &discovered {
                let prof = vectracraft_mono::measured_harmonics::analyze_dynamic_performance_cues(
                    &samples,
                    spec.sample_rate,
                    *f0_est,
                    *s0,
                    *s1,
                    &cfg,
                )?;
                events.push(prof);
            }
            let analysis_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let bundle = vectracraft_mono::measured_harmonics::DynamicPerformanceBundle {
                schema_version: 1,
                source_free: true,
                sample_rate: spec.sample_rate,
                total_samples: samples.len(),
                discovery_mode: "blind_autonomous_rms_autocorr".into(),
                events,
            };
            let cues_bytes = if compact_json {
                serde_json::to_vec(&bundle)?
            } else {
                serde_json::to_vec_pretty(&bundle)?
            };
            qa::write_new(Path::new(out_cues), &cues_bytes)?;
            let t1 = std::time::Instant::now();
            let rendered = vectracraft_mono::measured_harmonics::render_blind_bundle(
                &bundle,
                enable_texture,
            )?;
            let synthesis_ms = t1.elapsed().as_secs_f64() * 1000.0;
            vectracraft_mono::write_wav(spec.sample_rate, &rendered, Path::new(out_wav))?;
            let summaries: Vec<_> = bundle
                .events
                .iter()
                .map(|ev| {
                    serde_json::json!({
                        "start_s": ev.start_s,
                        "end_s": ev.end_s,
                        "frames": ev.frames.len(),
                        "inharmonicity_b": ev.inharmonicity_b,
                        "excitation_regime": ev.excitation_regime,
                        "interior_drop_db": ev.interior_drop_db,
                        "initial_f0_hz": ev.frames.first().map(|f| f.f0_hz).unwrap_or(0.0),
                    })
                })
                .collect();
            print_json(&serde_json::json!({
                "status": "OK",
                "sample_rate": spec.sample_rate,
                "duration_s": dur_s,
                "discovery_mode": bundle.discovery_mode,
                "events_count": bundle.events.len(),
                "events": summaries,
                "analysis_ms": analysis_ms,
                "synthesis_ms": synthesis_ms,
                "rtf_total": (analysis_ms + synthesis_ms) / 1000.0 / dur_s.max(1e-6),
                "cues_json_bytes": cues_bytes.len(),
                "output_sha256": vectracraft_mono::app_session::sha256_f32_slice(&rendered),
            }))
        }
        ["measured-harmonics", "render-cues", cues_path, out_wav, rest @ ..] => {
            let mut n_samples: Option<usize> = None;
            let mut enable_texture = true;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--samples" => {
                        n_samples = Some(rest.get(i + 1).ok_or("Missing --samples value")?.parse()?);
                        i += 2;
                    }
                    "--no-texture" => {
                        enable_texture = false;
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown render-cues flag '{other}'").into());
                    }
                }
            }
            let bytes = read_bounded_json_bytes(Path::new(cues_path))?;
            let profile: vectracraft_mono::measured_harmonics::DynamicHarmonicProfile =
                serde_json::from_slice(&bytes)?;
            profile.validate()?;
            let max_samples = (profile.sample_rate as usize).saturating_mul(3600);
            let n = match n_samples {
                Some(explicit) => explicit,
                None => {
                    let est = (profile.end_s * f64::from(profile.sample_rate)).ceil();
                    if !est.is_finite() || est < 0.0 || est > max_samples as f64 {
                        return Err("Cue profile duration exceeds 1-hour render limit".into());
                    }
                    est as usize
                }
            };
            if n > max_samples {
                return Err(format!(
                    "Requested render length ({n} samples) exceeds 1-hour cap ({max_samples})"
                )
                .into());
            }
            let rendered = vectracraft_mono::measured_harmonics::render_dynamic_performance(
                &profile,
                n,
                enable_texture,
                false,
                1.0,
            )?;
            vectracraft_mono::pipeline::write_wav_f32_atomic(
                Path::new(out_wav),
                profile.sample_rate,
                &rendered,
            )?;
            print_json(&serde_json::json!({
                "status": "OK",
                "samples": rendered.len(),
                "output_sha256": vectracraft_mono::app_session::sha256_f32_slice(&rendered),
            }))
        }
        ["measured-harmonics", "render-bundle", bundle_path, out_wav, rest @ ..] => {
            let mut enable_texture = true;
            for flag in rest {
                match *flag {
                    "--no-texture" => enable_texture = false,
                    other => {
                        return Err(format!("Unknown render-bundle flag '{other}'").into());
                    }
                }
            }
            let bytes = read_bounded_json_bytes(Path::new(bundle_path))?;
            let bundle: vectracraft_mono::measured_harmonics::DynamicPerformanceBundle =
                serde_json::from_slice(&bytes)?;
            bundle.validate()?;
            let rendered = vectracraft_mono::measured_harmonics::render_blind_bundle(
                &bundle,
                enable_texture,
            )?;
            vectracraft_mono::pipeline::write_wav_f32_atomic(
                Path::new(out_wav),
                bundle.sample_rate,
                &rendered,
            )?;
            print_json(&serde_json::json!({
                "status": "OK",
                "schema_version": bundle.schema_version,
                "sample_rate": bundle.sample_rate,
                "samples": rendered.len(),
                "events_count": bundle.events.len(),
                "enable_texture": enable_texture,
                "output_sha256": vectracraft_mono::app_session::sha256_f32_slice(&rendered),
            }))
        }
        ["audit-vector-layer", rest @ ..] => {
            let mut input_wav: Option<&str> = None;
            let mut f0_override: Option<f64> = None;
            let mut json_out: Option<&str> = None;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--input" => {
                        input_wav = Some(rest.get(i + 1).ok_or("Missing --input WAV path")?);
                        i += 2;
                    }
                    "--f0" => {
                        f0_override = Some(rest.get(i + 1).ok_or("Missing --f0 Hz value")?.parse()?);
                        i += 2;
                    }
                    "--json-out" => {
                        json_out = Some(rest.get(i + 1).ok_or("Missing --json-out path")?);
                        i += 2;
                    }
                    other => {
                        return Err(format!("Unknown audit-vector-layer flag '{other}'").into());
                    }
                }
            }
            if let Some(wav_path) = input_wav {
                let (spec, samples) = qa::read_audio(Path::new(wav_path))?;
                if spec.channels != 1 {
                    return Err("Expected mono WAV for audit-vector-layer --input".into());
                }
                let sha = vectracraft_mono::app_session::sha256_f32_slice(&samples);
                let snap = vectracraft_mono::vector_audit::audit_mono_f32_buffer(
                    &sha,
                    &samples,
                    spec.sample_rate,
                    f0_override,
                    vectracraft_mono::vector_audit::VectorLayerMixControls::default(),
                )
                .ok_or("Audio buffer too short or invalid sample rate for 7-Gate vector audit")?;
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&snap)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&snap)?;
                if !snap.gates.all_gates_passed {
                    return Err("7-Gate perceptual vector-layer audit FAILED on input WAV".into());
                }
                Ok(())
            } else {
                let report = vectracraft_mono::vector_audit::run_vector_layer_self_audit_suite();
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&report)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&report)?;
                if report.get("passed").and_then(serde_json::Value::as_bool) != Some(true) {
                    return Err("7-Gate perceptual vector-layer self-audit suite FAILED".into());
                }
                Ok(())
            }
        }
        ["audit-hdr-solid", rest @ ..] => {
            let mut input_wav: Option<&str> = None;
            let mut prior_id: Option<&str> = None;
            let mut cutoff_hz: f64 = 0.0;
            let mut dropout_window_s: Option<[f64; 2]> = None;
            let mut force_study12 = false;
            let mut out_wav: Option<&str> = None;
            let mut out_trash_wav: Option<&str> = None;
            let mut json_out: Option<&str> = None;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--input" => {
                        input_wav = Some(rest.get(i + 1).ok_or("Missing --input WAV path")?);
                        i += 2;
                    }
                    "--prior" => {
                        prior_id = Some(rest.get(i + 1).ok_or("Missing --prior CATALOG_204 ID")?);
                        i += 2;
                    }
                    "--cutoff-hz" => {
                        let parsed: f64 = rest
                            .get(i + 1)
                            .ok_or("Missing --cutoff-hz value")?
                            .parse()?;
                        if !parsed.is_finite() || parsed < 0.0 {
                            return Err(format!(
                                "Invalid --cutoff-hz value '{parsed}'; must be finite and >= 0"
                            )
                            .into());
                        }
                        cutoff_hz = parsed;
                        i += 2;
                    }
                    "--dropout" => {
                        let raw_span = rest
                            .get(i + 1)
                            .ok_or("Missing --dropout START_S:END_S span")?;
                        let (a_str, b_str) = raw_span
                            .split_once(':')
                            .ok_or("Expected --dropout START_S:END_S")?;
                        let a: f64 = a_str.parse()?;
                        let b: f64 = b_str.parse()?;
                        if !a.is_finite() || !b.is_finite() || b <= a || a < 0.0 {
                            return Err("Invalid --dropout span (expected 0 <= START_S < END_S)"
                                .into());
                        }
                        dropout_window_s = Some([a, b]);
                        i += 2;
                    }
                    "--study12-suite" => {
                        force_study12 = true;
                        i += 1;
                    }
                    "--out-wav" => {
                        out_wav = Some(rest.get(i + 1).ok_or("Missing --out-wav path")?);
                        i += 2;
                    }
                    "--out-trash-wav" => {
                        out_trash_wav =
                            Some(rest.get(i + 1).ok_or("Missing --out-trash-wav path")?);
                        i += 2;
                    }
                    "--json-out" => {
                        json_out = Some(rest.get(i + 1).ok_or("Missing --json-out path")?);
                        i += 2;
                    }
                    other if !other.starts_with('-') && input_wav.is_none() => {
                        input_wav = Some(other);
                        i += 1;
                    }
                    other => {
                        return Err(format!("Unknown audit-hdr-solid flag '{other}'").into());
                    }
                }
            }
            if let Some(wav_path) = input_wav.filter(|_| !force_study12) {
                let (spec, samples) = qa::read_audio(Path::new(wav_path))?;
                if spec.channels != 1 {
                    return Err("Expected 1-channel mono WAV for audit-hdr-solid --input".into());
                }
                let sha = vectracraft_mono::app_session::sha256_f32_slice(&samples);
                let controls = vectracraft_mono::book_priors::HdrSolidGradingControls {
                    damaged_cutoff_hz: if cutoff_hz.is_finite() && cutoff_hz > 0.0 {
                        cutoff_hz
                    } else {
                        0.0
                    },
                    dropout_window_s,
                    ..vectracraft_mono::book_priors::HdrSolidGradingControls::default()
                };
                let (solid, trash, report) =
                    vectracraft_mono::vector_audit::audit_hdr_solid_buffer_with_outputs(
                        &sha,
                        &samples,
                        spec.sample_rate,
                        prior_id,
                        controls,
                    )
                    .ok_or("Audio buffer too short or unsupported sample rate for HDR solid audit")?;
                if let Some(dst_wav) = out_wav {
                    vectracraft_mono::pipeline::write_wav_f32_atomic(
                        Path::new(dst_wav),
                        spec.sample_rate,
                        &solid,
                    )?;
                }
                if let Some(dst_trash) = out_trash_wav {
                    vectracraft_mono::pipeline::write_wav_f32_atomic(
                        Path::new(dst_trash),
                        spec.sample_rate,
                        &trash,
                    )?;
                }
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&report)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&report)?;
                if !report.all_gates_passed {
                    return Err("Laws 25-28 HDR solidification buffer audit FAILED".into());
                }
                Ok(())
            } else {
                let suite = vectracraft_mono::vector_audit::run_study12_hdr_solid_suite();
                if let Some(out_path) = json_out {
                    let bytes = serde_json::to_vec_pretty(&suite)?;
                    qa::write_new(Path::new(out_path), &bytes)?;
                }
                print_json(&suite)?;
                if !suite.passed {
                    return Err("Study 12 (Laws 25-28) synthetic proof suite FAILED".into());
                }
                Ok(())
            }
        }
        ["verify-blind-bundle-replay", rest @ ..] => {
            let mut json_out: Option<&str> = None;
            let mut keep_temp = false;
            let mut i = 0_usize;
            while i < rest.len() {
                match rest[i] {
                    "--json-out" => {
                        json_out = Some(rest.get(i + 1).ok_or("Missing --json-out path")?);
                        i += 2;
                    }
                    "--keep-temp" => {
                        keep_temp = true;
                        i += 1;
                    }
                    other => {
                        return Err(
                            format!("Unknown verify-blind-bundle-replay flag '{other}'").into()
                        );
                    }
                }
            }
            verify_blind_bundle_replay_cmd(json_out.map(Path::new), keep_temp)
        }
        _ => Err(concat!(
            "Usage: vectracraft-qa stereo INPUT | engineering INPUT | measure INPUT | spectrogram INPUT OUTPUT.svg | ",
            "repeat-baseline --slot <SLOT|all> [--manifest PATH] [--corpus-dir DIR] [--json-out PATH] | ",
            "audit-vector-layer [--input WAV] [--f0 HZ] [--json-out PATH] | ",
            "audit-hdr-solid [--input WAV] [--prior ID] [--cutoff-hz HZ] [--dropout A:B] [--study12-suite] [--out-wav PATH] [--out-trash-wav PATH] [--json-out PATH] | ",
            "verify-blind-bundle-replay [--json-out PATH] [--keep-temp] | ",
            "measured-harmonics analyze-render INPUT.wav OUT_CUES.json OUT_RENDER.wav --f0 HZ [--start S] [--end S] [--hop-s H] [--inharmonicity B] [--auto-inharmonicity] [--noise-bands N] [--max-harmonics K] [--gate-quiet-noise] [--compact] [--seed U64] [--gain-scale G] [--no-texture] [--static-harmonics] [--adaptive-window] [--follow-pitch] | ",
            "measured-harmonics auto-reconstruct INPUT.wav OUT_CUES.json OUT_RENDER.wav [--hop-s H] [--noise-bands N] [--max-harmonics K] [--no-auto-inharmonicity] [--no-gate-quiet-noise] [--no-texture] [--pretty] | ",
            "measured-harmonics render-cues CUES.json OUT_RENDER.wav [--samples N] [--no-texture] | ",
            "measured-harmonics render-bundle BUNDLE.json OUT_RENDER.wav [--no-texture] | ",
            "qualify-sources MANIFEST.json CRITERIA.json OUT_DIR [--case ID] [--pitch-placement off|on] | ",
            "package-qualification-evidence MANIFEST.json CRITERIA.json OUT_DIR [--pitch-placement off|on] | ",
            "generate-coverage-matrix MANIFEST.json OUT_MATRIX.json | ",
            "six-note OUTPUT.wav | gap-grid INPUT | gap-corpus INPUT_DIR | compare-pcm LEFT RIGHT | ",
            "hash FILE | audit-migration RETIRED_DIR CRATE | source-inventory CRATE | verify-source CRATE MANIFEST | ",
            "preflight CRATE [PLATFORM core|desktop skip|advisories] | guitar-legacy|guitar-boundaries GUITAR_ROOT | ",
            "guitar-verify INPUT NEW_DIR | guitar-variants INPUT CUES.json NEW_DIR all|VARIANT[,...] | ",
            "guitar-pitch-check REF.wav CAND.wav START_S END_S | ",
            "flute-layers|flute-faint|flute-cutoffs|flute-trace INPUT | verify-flute REPORT | ",
            "gesture|faint-export|accent-figure INPUT OUTPUT | cutoff-export|cue-passes INPUT NEW_DIR | ",
            "smoke INPUT_DIR | smoke-export INPUT_DIR NEW_DIR | six-samples|round2|round3|independent|masked-holdout PACK_ROOT | ",
            "sampler-run PACK_ROOT NEW_DIR plain|guard|shape | verify-corpus ROUND3 INDEPENDENT SIX | ",
            "capture-experiments|reference-match INPUT NEW_DIR | capture-figures DIR | response-figure OUTPUT.svg | reference-figures INPUT DIR"
        ).into()),
    }
}
