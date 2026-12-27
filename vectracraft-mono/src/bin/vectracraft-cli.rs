// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! VectraCraft offline factory CLI (`vectracraft-cli`) supporting `RSB1` Master Swatch
//! harvesting (`Laws 41–42`), 5-container Dual-Codec pocket probing (`Law 38`), and 4-format
//! clean-room sampler preflight (`Law 40`).

#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_CONTAINER_PROBE_BYTES: usize = 256 * 1024 * 1024;
const MAX_SAMPLER_PREFLIGHT_BYTES: usize = 128 * 1024 * 1024;

fn print_transducer_band_receipt(
    source_label: &str,
    receipt: &vc_codec::full_song_band_splicer::TransducerBandArchivalReceipt,
) {
    println!("Splice Master Audit: {source_label}");
    println!("  Summary: {}", receipt.one_line_summary());
    println!(
        "  Frames: {} @ {} Hz ({:.2} s) | Chunks: {} x {} frames | Peak Working RAM: {:.2} MB",
        receipt.total_frames,
        receipt.sample_rate,
        if receipt.sample_rate > 0 {
            (receipt.total_frames as f64) / f64::from(receipt.sample_rate)
        } else {
            0.0
        },
        receipt.chunks_processed,
        receipt.chunk_frames,
        (receipt.peak_working_ram_bytes as f64) / (1024.0 * 1024.0)
    );
    println!(
        "  Null Residual: {:.2} dBFS | Max Abs Err: {:.3e} | DC Offset (L/R): {:+.3e} / {:+.3e} | Subsonic (<18 Hz): {:.3}%",
        receipt.null_residual_dbfs,
        receipt.max_abs_reconstruction_err,
        receipt.dc_offset_left,
        receipt.dc_offset_right,
        receipt.subsonic_excursion_ratio * 100.0
    );
    for b in &receipt.bands {
        println!(
            "  - {:<34} Peak {:>7.2} dBFS | RMS {:>7.2} dBFS | Crest {:>5.2} dB | Share {:>5.1}% | Subsonic {:>5.2}% | Trans/Body {:>5.2}",
            b.band.label(),
            b.peak_dbfs,
            b.rms_dbfs,
            b.crest_db,
            b.energy_share_pct,
            b.subsonic_excursion_ratio * 100.0,
            b.transient_to_body_ratio
        );
    }
}

fn audit_wav_streaming(
    wav_path: &Path,
) -> Result<
    vc_codec::full_song_band_splicer::TransducerBandArchivalReceipt,
    Box<dyn std::error::Error>,
> {
    let meta = std::fs::metadata(wav_path)?;
    if !meta.is_file() {
        return Err(format!("Path '{}' is not a regular file", wav_path.display()).into());
    }
    let chunk_frames = vc_codec::full_song_band_splicer::FULL_SONG_STREAM_CHUNK_FRAMES;
    if let Ok(mut reader) = hound::WavReader::open(wav_path) {
        let spec = reader.spec();
        if spec.channels == 0 || !(8_000..=384_000).contains(&spec.sample_rate) {
            return Err(format!(
                "Unsupported WAV header in '{}': {} ch @ {} Hz",
                wav_path.display(),
                spec.channels,
                spec.sample_rate
            )
            .into());
        }
        let ch = usize::from(spec.channels);
        let mut splicer = vc_codec::full_song_band_splicer::FullSongStreamingSplicer::new(
            spec.sample_rate,
            chunk_frames,
        );
        let mut in_l = Vec::with_capacity(chunk_frames);
        let mut in_r = Vec::with_capacity(chunk_frames);
        let mut noop = |_chunk: vc_codec::full_song_band_splicer::SplicedStereoChunk<'_>| {};

        match spec.sample_format {
            hound::SampleFormat::Float => {
                let mut iter = reader.samples::<f32>();
                loop {
                    in_l.clear();
                    in_r.clear();
                    while in_l.len() < chunk_frames {
                        let Some(first) = iter.next() else {
                            break;
                        };
                        let l = first?;
                        let mut r = l;
                        for c_idx in 1..ch {
                            let v = iter.next().transpose()?.unwrap_or(0.0);
                            if c_idx == 1 {
                                r = v;
                            }
                        }
                        in_l.push(l);
                        in_r.push(r);
                    }
                    if in_l.is_empty() {
                        break;
                    }
                    splicer.push_stereo_chunk(&in_l, &in_r, &mut noop);
                }
            }
            hound::SampleFormat::Int => {
                let bits = spec.bits_per_sample.clamp(8, 32);
                let scale = 1.0_f64 / 2.0_f64.powi(i32::from(bits) - 1);
                let mut iter = reader.samples::<i32>();
                loop {
                    in_l.clear();
                    in_r.clear();
                    while in_l.len() < chunk_frames {
                        let Some(first) = iter.next() else {
                            break;
                        };
                        let l = (f64::from(first?) * scale) as f32;
                        let mut r = l;
                        for c_idx in 1..ch {
                            let v = iter.next().transpose()?.unwrap_or(0);
                            if c_idx == 1 {
                                r = (f64::from(v) * scale) as f32;
                            }
                        }
                        in_l.push(l);
                        in_r.push(r);
                    }
                    if in_l.is_empty() {
                        break;
                    }
                    splicer.push_stereo_chunk(&in_l, &in_r, &mut noop);
                }
            }
        }
        return Ok(splicer.finish(&mut noop));
    }

    // Fallback for extended WAV containers (e.g. 64-bit float or RF64/BW64) via universal decoder
    let raw = read_bounded_regular_file(wav_path, MAX_CONTAINER_PROBE_BYTES)?;
    let wav = vc_reperform::equal_depth_canvas::decode_universal_wav_bytes(&raw, None)?;
    let total_frames = wav.ch_data.iter().map(Vec::len).min().unwrap_or(0) as u64;
    let left_src: &[f64] = wav.ch_data.first().map_or(&[], Vec::as_slice);
    let right_src: &[f64] = if wav.ch_data.len() > 1 {
        wav.ch_data[1].as_slice()
    } else {
        left_src
    };
    Ok(
        vc_codec::full_song_band_splicer::stream_splice_full_song_transducer_bands(
            wav.sample_rate,
            total_frames,
            chunk_frames,
            |offset, out_l, out_r| {
                let start = offset as usize;
                let n = out_l.len().min(left_src.len().saturating_sub(start));
                for i in 0..n {
                    out_l[i] = left_src[start + i] as f32;
                    out_r[i] = right_src[start + i] as f32;
                }
                n
            },
            |_chunk| {},
        ),
    )
}

fn read_bounded_regular_file(
    path: &Path,
    max_bytes: usize,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(format!("Path '{}' is not a regular file", path.display()).into());
    }
    if meta.len() > max_bytes as u64 {
        return Err(format!(
            "File '{}' ({} bytes) exceeds maximum allowed size ({} bytes)",
            path.display(),
            meta.len(),
            max_bytes
        )
        .into());
    }
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        return Err(format!(
            "File '{}' grew past maximum allowed size ({} bytes) while reading",
            path.display(),
            max_bytes
        )
        .into());
    }
    Ok(buf)
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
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

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let cli_accept_flag_passed = raw_args
        .iter()
        .any(|arg| arg == vc_codec::VX_ACCEPT_EULA_CLI_FLAG);
    let args: Vec<String> = raw_args
        .into_iter()
        .filter(|arg| arg != vc_codec::VX_ACCEPT_EULA_CLI_FLAG)
        .collect();

    let mut snap = vectracraft_mono::settings_store::load_settings(None);
    if cli_accept_flag_passed {
        snap.settings
            .record_affirmative_eula_assent("cli_accept_eula_flag");
        let _ = vectracraft_mono::settings_store::save_settings(None, snap.settings.clone());
    }
    let env_accept = std::env::var(vc_codec::VX_ACCEPT_EULA_ENV_VAR).ok();
    let vx_key = std::env::var(vc_codec::VX_LICENSE_ENV_VAR).ok();
    let eula_status = vc_codec::evaluate_clickwrap_eula_gate(
        snap.settings.to_vx_eula_receipt().as_ref(),
        cli_accept_flag_passed,
        env_accept.as_deref(),
        vx_key.as_deref(),
    );
    if !eula_status.is_accepted() {
        return Err(format!(
            "{}\n\nAffirmative VCSAL-1.0 license acceptance required before running CLI commands: re-run once with --accept-eula (or set VECTRACRAFT_ACCEPT_EULA=1 in automated CI).",
            vc_codec::VCSAL_CONSPICUOUS_CLICKWRAP_NOTICE
        )
        .into());
    }
    if cli_accept_flag_passed && args.is_empty() {
        println!(
            "Recorded affirmative VCSAL-1.0 acceptance (LICENSE SHA-256: {}).",
            vc_codec::embedded_vcsal_license_sha256_hex()
        );
        return Ok(());
    }

    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        ["harvest-swatches", "--input-dir", input_dir, "--out", out_path] => {
            let swatches = vc_reperform::rosetta_swatches::harvest_directory_to_rsb1(
                Path::new(input_dir),
                Path::new(out_path),
            )?;
            println!(
                "Harvested {} Rosetta RSB1 swatches -> {}",
                swatches.len(),
                out_path
            );
        }
        ["harvest-swatches", "--bootstrap-204", "--out", out_path] => {
            let priors = vc_instruments::book_priors::all_book_priors();
            let mut swatches = Vec::with_capacity(priors.len());
            for prior in priors {
                swatches.push(
                    vc_instruments::book_priors::synthesize_swatch_for_book_prior(prior, 44_100),
                );
            }
            let out_p = Path::new(out_path);
            let rsb1 = vc_reperform::rosetta_swatches::pack_rosetta_swatch_bank(&swatches);
            write_bytes_atomic(out_p, &rsb1)?;
            println!(
                "Bootstrapped {} Rosetta RSB1 swatches ({:.2} MB) -> {}",
                swatches.len(),
                (rsb1.len() as f64) / (1024.0 * 1024.0),
                out_path
            );
        }
        ["probe-dual-codec", container_path] => {
            let raw =
                read_bounded_regular_file(Path::new(container_path), MAX_CONTAINER_PROBE_BYTES)?;
            match vc_codec::containers::probe_any_dual_codec_container(&raw) {
                Some((kind, payload)) => {
                    println!(
                        "Detected {:?} Dual-Codec container with {} B VCS1 pocket",
                        kind,
                        payload.len()
                    );
                }
                None => {
                    return Err(format!("No VCS1 pocket found in {container_path}").into());
                }
            }
        }
        ["sampler-preflight", sampler_path] => {
            let p = Path::new(sampler_path);
            let raw = read_bounded_regular_file(p, MAX_SAMPLER_PREFLIGHT_BYTES)?;
            let filename = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(sampler_path);
            let format = vc_codec::sampler_bridge::detect_clean_room_sampler_format(filename, &raw)
                .map_err(|e| format!("Sampler preflight rejected '{sampler_path}': {e:?}"))?;
            let vocab = vc_codec::sampler_bridge::DsEngineVocabulary::default();
            let catalog = vc_codec::sampler_bridge::dispatch_clean_room_sampler_import(
                filename, &raw, &vocab,
            )
            .map_err(|e| format!("Sampler preflight failed for '{sampler_path}': {e:?}"))?;
            println!(
                "Verified {:?} clean-room sampler '{}' ({} zones)",
                format,
                filename,
                catalog.zones.len()
            );
        }
        ["splice-master-audit", "--synthetic-4min"] => {
            let sr = 44_100_u32;
            let total_frames = u64::from(sr) * 240;
            let inv_sr = 1.0 / f64::from(sr);
            let receipt =
                vc_codec::full_song_band_splicer::stream_splice_full_song_transducer_bands(
                    sr,
                    total_frames,
                    vc_codec::full_song_band_splicer::FULL_SONG_STREAM_CHUNK_FRAMES,
                    |offset, out_l, out_r| {
                        let n = out_l.len().min(out_r.len());
                        for i in 0..n {
                            let t = ((offset + i as u64) as f64) * inv_sr;
                            let sub = 0.20 * (std::f64::consts::TAU * 55.0 * t).sin();
                            let body = 0.16 * (std::f64::consts::TAU * 185.0 * t).sin();
                            let vocal_l = 0.14 * (std::f64::consts::TAU * 880.0 * t).sin();
                            let vocal_r = 0.14 * (std::f64::consts::TAU * 880.0 * t + 0.3).sin();
                            let air = 0.05 * (std::f64::consts::TAU * 6_400.0 * t).sin();
                            out_l[i] = (sub + body + vocal_l + air) as f32;
                            out_r[i] = (sub + body * 0.95 + vocal_r + air) as f32;
                        }
                        n
                    },
                    |_chunk| {},
                );
            print_transducer_band_receipt("synthetic-4min-44.1kHz-stereo", &receipt);
        }
        ["splice-master-audit", wav_path] => {
            let receipt = audit_wav_streaming(Path::new(wav_path))?;
            print_transducer_band_receipt(wav_path, &receipt);
        }
        _ => {
            return Err(
                "Usage: vectracraft-cli [--accept-eula] <harvest-swatches --input-dir <DIR> --out <RSB1_PATH> | harvest-swatches --bootstrap-204 --out <RSB1_PATH> | probe-dual-codec <CONTAINER_PATH> | sampler-preflight <SAMPLER_PATH> | splice-master-audit <WAV_PATH|--synthetic-4min>>"
                    .into(),
            );
        }
    }
    Ok(())
}
