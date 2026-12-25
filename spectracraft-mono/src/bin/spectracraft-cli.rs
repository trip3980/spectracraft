// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! SpectraCraft offline factory CLI (`spectracraft-cli`) supporting `RSB1` Master Swatch
//! harvesting (`Laws 41–42`), 5-container Dual-Codec pocket probing (`Law 38`), and 4-format
//! clean-room sampler preflight (`Law 40`).

#![forbid(unsafe_code)]

use std::path::Path;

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
            if let Some(parent) = out_p.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            let rsb1 = sc_reperform::rosetta_swatches::pack_rosetta_swatch_bank(&swatches);
            std::fs::write(out_p, &rsb1)?;
            println!(
                "Bootstrapped {} Rosetta RSB1 swatches ({:.2} MB) -> {}",
                swatches.len(),
                (rsb1.len() as f64) / (1024.0 * 1024.0),
                out_path
            );
        }
        ["probe-dual-codec", container_path] => {
            let raw = std::fs::read(container_path)?;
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
        _ => {
            return Err(
                "Usage: spectracraft-cli harvest-swatches --input-dir <DIR> --out <RSB1_PATH> | harvest-swatches --bootstrap-204 --out <RSB1_PATH> | probe-dual-codec <CONTAINER_PATH>"
                    .into(),
            );
        }
    }
    Ok(())
}
