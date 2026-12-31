// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use vectracraft_mono::{qa, studio_catalog, Result};

const MAX_QA_JSON_BYTES: usize = 16 * 1024 * 1024;
const MAX_QA_HASH_BYTES: usize = 256 * 1024 * 1024;

fn read_bounded_regular_bytes(path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(format!("Path '{}' is not a regular file", path.display()).into());
    }
    if meta.len() > max_bytes as u64 {
        return Err(format!(
            "File '{}' ({} bytes) exceeds {} MiB limit",
            path.display(),
            meta.len(),
            max_bytes / (1024 * 1024)
        )
        .into());
    }
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        return Err(format!(
            "File '{}' exceeded {} MiB limit while reading",
            path.display(),
            max_bytes / (1024 * 1024)
        )
        .into());
    }
    Ok(buf)
}

fn read_bounded_json_bytes(path: &Path) -> Result<Vec<u8>> {
    read_bounded_regular_bytes(path, MAX_QA_JSON_BYTES)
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

mod audit_and_harmonics_cmds;
mod blind_replay;
mod export_cmds;
mod studio_cmds;
use self::audit_and_harmonics_cmds::*;
use self::blind_replay::verify_blind_bundle_replay_cmd;
use self::export_cmds::*;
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
            let load=|path:&str|->Result<serde_json::Value>{Ok(serde_json::from_slice(&read_bounded_json_bytes(Path::new(path))?)?)};
            let result=vectracraft_mono::metrics::verify_corpus_reports(&load(prior)?,&load(independent)?,&load(six)?)?;
            print_json(&result)?;if result["passed"]!=true{return Err("Frozen corpus acceptance failed".into());}Ok(())
        }
        ["verify-flute",input] => {
            let report=serde_json::from_slice(&read_bounded_json_bytes(Path::new(input))?)?;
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
        ["verify-source",root,manifest] => {let expected:serde_json::Value=serde_json::from_slice(&read_bounded_json_bytes(Path::new(manifest))?)?;let actual=vectracraft_mono::migration::source_inventory(Path::new(root))?;if actual!=expected{return Err("Source bundle fingerprints differ".into());}println!("All source fingerprints match");Ok(())},
        ["hash", input] => {
            let hash = vectracraft_mono::digest::sha256(&read_bounded_regular_bytes(Path::new(input), MAX_QA_HASH_BYTES)?);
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
            let bytes = read_bounded_json_bytes(Path::new(json_path))?;
            let next: vectracraft_mono::settings_store::VectraCraftSettings =
                serde_json::from_slice(&bytes)?;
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
        ["repeat-baseline", rest @ ..] => repeat_baseline_cmd(rest),
        ["measured-harmonics", "analyze-render", input, out_cues, out_wav, rest @ ..] => {
            measured_harmonics_analyze_render_cmd(input, out_cues, out_wav, rest)
        }
        ["measured-harmonics", "auto-reconstruct", input, out_cues, out_wav, rest @ ..] => {
            measured_harmonics_auto_reconstruct_cmd(input, out_cues, out_wav, rest)
        }
        ["measured-harmonics", "render-cues", cues_path, out_wav, rest @ ..] => {
            measured_harmonics_render_cues_cmd(cues_path, out_wav, rest)
        }
        ["measured-harmonics", "render-bundle", bundle_path, out_wav, rest @ ..] => {
            measured_harmonics_render_bundle_cmd(bundle_path, out_wav, rest)
        }
        ["audit-vector-layer", rest @ ..] => audit_vector_layer_cmd(rest),
        ["audit-hdr-solid", rest @ ..] => audit_hdr_solid_cmd(rest),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_reads_mic_label_sanitization_and_voicing_validation_hold() {
        assert!(read_bounded_regular_bytes(Path::new("."), MAX_QA_JSON_BYTES).is_err());

        let sources = studio_catalog::load_source_catalog_from_disk_or_embedded();
        let mics = studio_catalog::mic_catalog();
        let surfaces = studio_catalog::surface_catalog();
        let long_label = format!("  \x07Vocal\n{}\t ", "X".repeat(100));
        let rig_val = serde_json::json!({
            "mics": [{ "label": long_label }]
        });
        let rig = parse_studio_rig_config(&rig_val, &sources, &mics, &surfaces).unwrap();
        assert!(!rig.mics[0].label.chars().any(char::is_control));
        assert!(rig.mics[0].label.chars().count() <= 64);

        let bad_voicing = vectracraft_mono::reperform::VoicingControls {
            profile_guidance_strength: f64::NAN,
            ..Default::default()
        };
        assert!(validate_voicing_controls(&bad_voicing).is_err());
    }
}
