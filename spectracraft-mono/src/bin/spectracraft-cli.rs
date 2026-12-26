// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! SpectraCraft offline factory CLI (`spectracraft-cli`) supporting `RSB1` Master Swatch
//! harvesting (`Laws 41–42`), 5-container Dual-Codec pocket probing (`Law 38`), and 4-format
//! clean-room sampler preflight (`Law 40`).

#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_CONTAINER_PROBE_BYTES: usize = 256 * 1024 * 1024;
const MAX_SAMPLER_PREFLIGHT_BYTES: usize = 128 * 1024 * 1024;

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
    let args: Vec<String> = std::env::args().skip(1).collect();
    let strs: Vec<&str> = args.iter().map(String::as_str).collect();
    match strs.as_slice() {
        ["harvest-swatches", "--input-dir", input_dir, "--out", out_path] => {
            let swatches = sc_reperform::rosetta_swatches::harvest_directory_to_rsb1(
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
            let priors = sc_instruments::book_priors::all_book_priors();
            let mut swatches = Vec::with_capacity(priors.len());
            for prior in priors {
                swatches.push(
                    sc_instruments::book_priors::synthesize_swatch_for_book_prior(prior, 44_100),
                );
            }
            let out_p = Path::new(out_path);
            let rsb1 = sc_reperform::rosetta_swatches::pack_rosetta_swatch_bank(&swatches);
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
        _ => {
            return Err(
                "Usage: spectracraft-cli harvest-swatches --input-dir <DIR> --out <RSB1_PATH> | harvest-swatches --bootstrap-204 --out <RSB1_PATH> | probe-dual-codec <CONTAINER_PATH> | sampler-preflight <SAMPLER_PATH>"
                    .into(),
            );
        }
    }
    Ok(())
}
