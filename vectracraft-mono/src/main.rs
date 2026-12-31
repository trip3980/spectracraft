// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
use std::io::{Read, Write};
use std::path::Path;
use vectracraft_mono::{analyze_with_texture, load_wav, render_wav, Model, Result};

fn read_bounded_regular_json<T: serde::de::DeserializeOwned>(
    path: &Path,
    limit: u64,
    too_large_msg: &str,
) -> Result<T> {
    let file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err("Expected a regular JSON file, not a pipe, device, or directory".into());
    }
    if meta.len() > limit {
        return Err(too_large_msg.into());
    }
    let mut bytes = Vec::with_capacity((meta.len() as usize).min(1024 * 1024));
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(too_large_msg.into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = parent.join(format!(".{stem}.{}.{nanos}.tmp", std::process::id()));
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
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [action,input,output] if action=="analyze-harmonic" || action=="analyze-flute" => {
            let(rate,wave)=load_wav(Path::new(input))?;
            let profile=if action=="analyze-flute"{vectracraft_mono::harmonic::Profile::FluteReference}else{Default::default()};
            let packet=vectracraft_mono::harmonic::analyze(&wave,rate,profile)?;
            vectracraft_mono::qa::write_new(Path::new(output),&serde_json::to_vec_pretty(&packet)?)?;
        }
        [action,input,output] if action=="render-harmonic" => {
            let packet: vectracraft_mono::harmonic::Packet =
                read_bounded_regular_json(Path::new(input), 64 * 1024 * 1024, "Packet too large")?;
            let samples=vectracraft_mono::harmonic::render(&packet,734,false,false)?.mix();
            vectracraft_mono::write_wav(packet.rate,&samples,Path::new(output))?;
        }
        [action,input,output] if action=="analyze-layers" || action=="analyze-layers-faint" => {
            let (rate,wave)=load_wav(Path::new(input))?;
            let packet=vectracraft_mono::edge::analyze(&wave,rate,vectracraft_mono::edge::Options{faint:action=="analyze-layers-faint",..Default::default()})?;
            vectracraft_mono::qa::write_new(Path::new(output),&serde_json::to_vec_pretty(&packet)?)?;
        }
        [action,input,output] if action=="render-layers" => {
            let packet: vectracraft_mono::edge::Packet = read_bounded_regular_json(
                Path::new(input),
                64 * 1024 * 1024,
                "Layer packet too large",
            )?;
            let rendered=vectracraft_mono::workspace::render(&packet,734)?;
            let gain=rendered.headroom(&[]);
            std::fs::create_dir(output)?;
            for (name,stem) in ["pitch","ring","texture","accent"].iter().zip(&rendered.stems) {
                let samples:Vec<_>=stem.iter().map(|v|v*gain).collect();
                vectracraft_mono::write_wav(packet.base.rate,&samples,&Path::new(output).join(format!("{name}.wav")))?;
            }
            let mix:Vec<_>=rendered.mix(&Default::default())?.into_iter().map(|v|v*gain).collect();
            vectracraft_mono::write_wav(packet.base.rate,&mix,&Path::new(output).join("mix.wav"))?;
            vectracraft_mono::qa::write_new(&Path::new(output).join("export.json"),&serde_json::to_vec_pretty(&serde_json::json!({"common_gain":gain,"seed":734}))?)?;
        }
        [action,input,output,start,end] if action=="repair-gap" => {
            vectracraft_mono::gap::repair_wav(Path::new(input),Path::new(output),start.to_string_lossy().parse()?,end.to_string_lossy().parse()?)?;
        }
        [action,input,output] if action=="analyze" || action=="analyze-texture" => {
            let (rate,wave)=load_wav(Path::new(input))?; let model=analyze_with_texture(&wave,rate,action=="analyze-texture")?;
            vectracraft_mono::qa::write_new(Path::new(output),&serde_json::to_vec(&model)?)?;
        }
        [action,input,output] if action=="measure-attacks" => {
            let (rate,wave)=load_wav(Path::new(input))?;
            let evidence=vectracraft_mono::attack_guard::measure_quiet_attacks(&wave,rate)?;
            vectracraft_mono::qa::write_new(Path::new(output),&serde_json::to_vec(&evidence)?)?;
        }
        [action,input,output] if action=="analyze-guitar-legacy" => {
            let (spec,wave)=vectracraft_mono::qa::read_audio(Path::new(input))?;
            if spec.channels!=1 {return Err("Expected mono guitar".into());}
            let rate=spec.sample_rate;
            let cues=vectracraft_mono::reperform::analyze_guitar_legacy(&wave,rate)?;
            vectracraft_mono::qa::write_new(Path::new(output),&serde_json::to_vec_pretty(&cues)?)?;
        }
        [action,input,output] if action=="analyze-guitar" || action=="rebuild-dry-guitar" => {
            let performance=vectracraft_mono::reperform::analyze_guitar_wav(Path::new(input))?;
            if action=="rebuild-dry-guitar" {
                performance.write_dry_wav(Path::new(output))?;
            } else {
                vectracraft_mono::qa::write_new(Path::new(output),&serde_json::to_vec(&performance)?)?;
            }
        }
        [action,input,output] if action=="render-dry-guitar" => {
            use vectracraft_mono::reperform::Performance;
            let performance: Performance = read_bounded_regular_json(
                Path::new(input),
                16 * 1024 * 1024,
                "Cue file is too large",
            )?;
            performance.validate_source_free_packet()?;
            performance.write_dry_wav(Path::new(output))?;
        }
        [action,input,source_idx,output] if action=="render-dry-source" => {
            use vectracraft_mono::{reperform::Performance, studio_catalog};
            let performance: Performance = read_bounded_regular_json(
                Path::new(input),
                16 * 1024 * 1024,
                "Cue file is too large",
            )?;
            performance.validate_source_free_packet()?;
            let sources=studio_catalog::load_source_catalog_from_disk_or_embedded();
            let idx: usize = source_idx.to_string_lossy().parse()?;
            let src=studio_catalog::get_validated_source(&sources, idx)?;
            performance.write_dry_wav_for_source(src, Path::new(output))?;
        }
        [action,input,output] if action=="render" => {
            let model: Model = read_bounded_regular_json(
                Path::new(input),
                32 * 1024 * 1024,
                "Feature file is too large",
            )?;
            let gain=render_wav(&model,12345,Path::new(output))?;
            println!("Export gain: {gain:.6}; render seed: 12345");
        }
        [action,input,cues,output,selection] if action=="export-guitar-variants" => {
            let report=vectracraft_mono::qa::export_guitar_variants(
                Path::new(input),
                Path::new(cues),
                Path::new(output),
                &selection.to_string_lossy(),
                vectracraft_mono::capture::DryReviewStatus::NotReviewed,
            )?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        [action,input,cues,output,selection,flag] if action=="export-guitar-variants" && flag=="--human-approved" => {
            let report=vectracraft_mono::qa::export_guitar_variants(
                Path::new(input),
                Path::new(cues),
                Path::new(output),
                &selection.to_string_lossy(),
                vectracraft_mono::capture::DryReviewStatus::ApprovedByHuman,
            )?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        [action,input,output,room,mic,x,y,z] if action=="capture" || action=="capture-tail" => {
            use vectracraft_mono::capture::{render,predict,Room,Mic,Setup};
            let room=match room.to_str() {Some("direct")=>Room::Direct,Some("studio")=>Room::Studio,Some("hall")=>Room::Hall,Some("booth")=>Room::Booth,Some("chamber")=>Room::Chamber,Some("open")=>Room::Open,_=>return Err("Expected direct, booth, studio, chamber, hall or open".into())};
            let mic=mic.to_str().and_then(Mic::parse).ok_or("Expected omni, wide, cardioid, super or figure8")?;
            let mut offset=[0.;3];
            for (t,v) in offset.iter_mut().zip([x,y,z]) {
                let parsed: f32 = v.to_string_lossy().parse()?;
                if !parsed.is_finite() {
                    return Err("Capture offset coordinates must be finite numbers".into());
                }
                *t = parsed;
            }
            let setup=Setup{room,mic,offset,..Setup::default()};
            let (rate,source)=load_wav(Path::new(input))?;
            let y=if action=="capture-tail" { vectracraft_mono::capture::render_with_tail(&source,rate,setup) } else { render(&source,rate,setup) };
            let gain=vectracraft_mono::write_wav(rate,&y,Path::new(output))?;
            println!("{:?}; WAV export gain {gain}",predict(setup));
        }
        [action, flag_in, input_dir, flag_out, out_path]
            if action == "harvest-swatches" && flag_in == "--input-dir" && flag_out == "--out" =>
        {
            let swatches = vc_reperform::rosetta_swatches::harvest_directory_to_rsb1(
                Path::new(input_dir),
                Path::new(out_path),
            )?;
            println!(
                "Harvested {} Rosetta RSB1 swatches -> {}",
                swatches.len(),
                Path::new(out_path).display()
            );
        }
        [action, flag_boot, flag_out, out_path]
            if action == "harvest-swatches" && flag_boot == "--bootstrap-204" && flag_out == "--out" =>
        {
            let mut swatches = Vec::with_capacity(vc_instruments::book_priors::all_book_priors().len());
            for prior in vc_instruments::book_priors::all_book_priors() {
                swatches.push(vc_instruments::book_priors::synthesize_swatch_for_book_prior(
                    prior, 44_100,
                ));
            }
            let out_p = Path::new(out_path);
            let rsb1 = vc_reperform::rosetta_swatches::pack_rosetta_swatch_bank(&swatches);
            write_bytes_atomic(out_p, &rsb1)?;
            println!(
                "Bootstrapped {} Rosetta RSB1 swatches ({:.2} MB) -> {}",
                swatches.len(),
                (rsb1.len() as f64) / (1024.0 * 1024.0),
                out_p.display()
            );
        }
        _ => return Err("Usage: vectracraft-cli harvest-swatches --input-dir <DIR> --out <RSB1_PATH> | harvest-swatches --bootstrap-204 --out <RSB1_PATH> | analyze-layers|analyze-layers-faint INPUT.wav PACKET.json | render-layers PACKET.json NEW_DIR | analyze-harmonic|analyze-flute INPUT.wav PACKET.json | render-harmonic PACKET.json OUTPUT.wav | analyze-guitar-legacy INPUT.wav CUES.json | analyze|analyze-texture INPUT.wav FEATURES.json | render FEATURES.json OUTPUT.wav | analyze-guitar INPUT.wav CUES.json | render-dry-guitar CUES.json OUTPUT.wav | rebuild-dry-guitar INPUT.wav OUTPUT.wav | export-guitar-variants INPUT.wav CUES.json NEW_DIR all|VARIANT[,VARIANT...] | measure-attacks INPUT.wav ATTACKS.json | repair-gap INPUT.wav OUTPUT.wav START_FRAME END_FRAME | capture|capture-tail INPUT.wav OUTPUT.wav ROOM MIC X Y Z".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_bounded_regular_json_rejects_directories_and_non_regular_paths() {
        let dir_err =
            read_bounded_regular_json::<serde_json::Value>(Path::new("."), 1024, "Too large");
        assert!(dir_err.is_err());
        #[cfg(unix)]
        {
            let dev_zero = Path::new("/dev/zero");
            if dev_zero.exists() {
                assert!(read_bounded_regular_json::<serde_json::Value>(
                    dev_zero,
                    1024,
                    "Too large",
                )
                .is_err());
            }
        }
    }
}
