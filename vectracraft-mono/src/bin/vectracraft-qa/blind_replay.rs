// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Autonomous blind bundle replay verification CLI subcommand.
use super::*;

fn blind_replay_next_unit_f64(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
}

fn generate_two_note_string_fixture(rate: u32) -> Vec<f64> {
    let dur_s = 1.60_f64;
    let n = (f64::from(rate) * dur_s).round() as usize;
    let mut samples = vec![0.0_f64; n];
    let mut rng_state = 20_261_220_u64;

    let mut add_note =
        |t0: f64, t1: f64, f0: f64, partials: &[(usize, f64, f64)], noise_amp: f64| {
            let i0 = (t0 * f64::from(rate)).round() as usize;
            let i1 = n.min((t1 * f64::from(rate)).round() as usize);
            let mut phases: Vec<f64> = partials
                .iter()
                .map(|(k, _, _)| 0.25 * (*k as f64))
                .collect();
            for (offset, sample_slot) in samples[i0..i1].iter_mut().enumerate() {
                let i = i0 + offset;
                let dt = (offset as f64) / f64::from(rate);
                let rem = ((i1 - i) as f64) / f64::from(rate);
                let env = (dt / 0.015).min(1.0) * (rem / 0.045).min(1.0);
                let mut val = 0.0_f64;
                for (idx, &(k, amp, decay)) in partials.iter().enumerate() {
                    let kf = k as f64;
                    let fk = kf * f0 * (1.0 + 4.0e-5 * kf * kf).sqrt();
                    phases[idx] += 2.0 * std::f64::consts::PI * fk / f64::from(rate);
                    val += amp * (-decay * dt).exp() * phases[idx].sin();
                }
                if noise_amp > 0.0 {
                    let u = blind_replay_next_unit_f64(&mut rng_state);
                    val += noise_amp * (u * 2.0 - 1.0) * (-1.5 * dt).exp();
                }
                *sample_slot += 0.20 * env * val;
            }
        };

    // Note 1: A3 (220 Hz) [0.06..0.56s], Note 2: E4 (329.63 Hz) [0.96..1.50s], gap [0.56..0.96s]
    add_note(
        0.06,
        0.56,
        220.0,
        &[
            (1, 1.0, 0.4),
            (2, 0.65, 0.9),
            (3, 0.45, 1.6),
            (4, 0.30, 2.2),
            (5, 0.18, 2.8),
        ],
        0.04,
    );
    add_note(
        0.96,
        1.50,
        329.63,
        &[
            (1, 1.0, 0.35),
            (2, 0.55, 0.8),
            (3, 0.35, 1.4),
            (4, 0.22, 2.0),
            (5, 0.14, 2.6),
        ],
        0.03,
    );
    samples
}

fn write_mono_pcm16_from_f64(path: &Path, rate: u32, samples: &[f64]) -> Result<()> {
    let pcm: Vec<i16> = samples
        .iter()
        .map(|s| (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
        .collect();
    qa::write_wav_new_i16(rate, &pcm, path)
}

fn read_mono_wav_f32(path: &Path) -> Result<(u32, Vec<f32>)> {
    let (spec, samples) = qa::read_audio(path)?;
    if spec.channels != 1 {
        return Err(format!(
            "Expected mono WAV at {}, got {} channels",
            path.display(),
            spec.channels
        )
        .into());
    }
    Ok((spec.sample_rate, samples))
}

fn slice_rms_f64(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = xs.iter().map(|v| v * v).sum();
    (sum_sq / (xs.len() as f64)).sqrt()
}

fn simple_centroid_hz(xs: &[f64], rate: u32) -> f64 {
    let n_fft = 2048_usize;
    if xs.len() < n_fft {
        return 0.0;
    }
    let start = (xs.len() / 2).saturating_sub(n_fft / 2);
    let seg = &xs[start..start + n_fft];
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let rate_f = f64::from(rate);
    for b in 0..64_usize {
        let hz = 80.0 * (12_000.0_f64 / 80.0).powf((b as f64) / 63.0);
        if hz >= rate_f * 0.45 {
            break;
        }
        let step = 2.0 * std::f64::consts::PI * hz / rate_f;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (i, &v) in seg.iter().enumerate() {
            let w = 0.5
                * (1.0 - (2.0 * std::f64::consts::PI * (i as f64) / ((n_fft - 1) as f64)).cos());
            let ang = step * (i as f64);
            let (s, c) = ang.sin_cos();
            re += v * w * c;
            im -= v * w * s;
        }
        let mag = re.hypot(im);
        num += hz * mag;
        den += mag;
    }
    if den > 1.0e-12 {
        num / den
    } else {
        0.0
    }
}

fn round_places(val: f64, places: i32) -> f64 {
    let factor = 10.0_f64.powi(places);
    (val * factor).round() / factor
}

fn run_fresh_qa_subcommand(exe: &Path, args: &[&str]) -> Result<std::process::Output> {
    let out = std::process::Command::new(exe).args(args).output()?;
    Ok(out)
}

fn run_fresh_qa_checked(exe: &Path, args: &[&str]) -> Result<serde_json::Value> {
    let out = run_fresh_qa_subcommand(exe, args)?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "vectracraft-qa child command {:?} failed ({}): {}",
            args,
            out.status,
            stderr.trim()
        )
        .into());
    }
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    Ok(parsed)
}

pub(super) fn verify_blind_bundle_replay_cmd(
    json_out: Option<&Path>,
    keep_temp: bool,
) -> Result<()> {
    let exe = std::env::current_exe()?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let work =
        std::env::temp_dir().join(format!("sc-blind-replay-{}-{}", std::process::id(), nanos));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&work)?;
    }
    #[cfg(not(unix))]
    {
        std::fs::DirBuilder::new().create(&work)?;
    }

    let result = verify_blind_bundle_replay_inner(&exe, &work, json_out);
    if !keep_temp {
        let _ = std::fs::remove_dir_all(&work);
    }
    result
}

fn verify_blind_bundle_replay_inner(
    exe: &Path,
    work: &Path,
    json_out: Option<&Path>,
) -> Result<()> {
    let rate = 44_100_u32;
    let fixture = generate_two_note_string_fixture(rate);
    let input_wav = work.join("string_fixture.wav");
    write_mono_pcm16_from_f64(&input_wav, rate, &fixture)?;
    let dur_s = (fixture.len() as f64) / f64::from(rate);

    let input_wav_s = input_wav.to_str().ok_or("Non-UTF8 temp path")?;

    // 1. Fresh-process auto-reconstruct (first pass)
    let bundle_path = work.join("bundle.json");
    let first_wav = work.join("first.wav");
    let bundle_s = bundle_path.to_str().ok_or("Non-UTF8 bundle path")?;
    let first_s = first_wav.to_str().ok_or("Non-UTF8 first wav path")?;
    let t0 = std::time::Instant::now();
    let j1 = run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "auto-reconstruct",
            input_wav_s,
            bundle_s,
            first_s,
        ],
    )?;
    let auto_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Isolated fresh-process replay (directory contains ONLY bundle.json)
    let isolated = work.join("isolated");
    std::fs::create_dir_all(&isolated)?;
    let iso_bundle = isolated.join("bundle.json");
    std::fs::copy(&bundle_path, &iso_bundle)?;
    let mut entries = Vec::new();
    for ent in std::fs::read_dir(&isolated)? {
        let ent = ent?;
        entries.push(ent.file_name().to_string_lossy().into_owned());
    }
    if entries != ["bundle.json"] {
        return Err(
            format!("Isolated dir must contain only bundle.json, found {entries:?}").into(),
        );
    }
    let replay_wav = isolated.join("replay.wav");
    let iso_bundle_s = iso_bundle.to_str().ok_or("Non-UTF8 iso bundle path")?;
    let replay_s = replay_wav.to_str().ok_or("Non-UTF8 replay wav path")?;
    let t1 = std::time::Instant::now();
    let j_rep = run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "render-bundle",
            iso_bundle_s,
            replay_s,
        ],
    )?;
    let replay_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let (r_first, s_first) = read_mono_wav_f32(&first_wav)?;
    let (r_rep, s_rep) = read_mono_wav_f32(&replay_wav)?;
    if r_first != rate || r_rep != rate {
        return Err(format!(
            "Sample rate mismatch: first={r_first}, replay={r_rep}, expected={rate}"
        )
        .into());
    }
    if s_first.len() != fixture.len() || s_rep.len() != fixture.len() {
        return Err(
            "Sample length mismatch between auto-reconstruct, render-bundle, and fixture".into(),
        );
    }
    let bits_match = s_first
        .iter()
        .zip(s_rep.iter())
        .all(|(a, b)| a.to_bits() == b.to_bits());
    if !bits_match {
        return Err("Fresh-process render-bundle samples differ from auto-reconstruct!".into());
    }
    if j1.get("output_sha256") != j_rep.get("output_sha256") {
        return Err(
            "output_sha256 mismatch between auto-reconstruct and isolated render-bundle".into(),
        );
    }
    let first_file_sha = vectracraft_mono::digest::sha256(&std::fs::read(&first_wav)?);
    let replay_file_sha = vectracraft_mono::digest::sha256(&std::fs::read(&replay_wav)?);
    if first_file_sha != replay_file_sha {
        return Err("WAV file SHA-256 mismatch between auto-reconstruct and render-bundle".into());
    }

    // Silence gap check [0.62s .. 0.90s]
    let gap_lo = (0.62 * f64::from(rate)) as usize;
    let gap_hi = ((0.90 * f64::from(rate)) as usize).min(s_rep.len());
    let gap_max_abs = s_rep[gap_lo..gap_hi]
        .iter()
        .fold(0.0_f32, |acc, v| acc.max(v.abs()));
    if gap_max_abs != 0.0 {
        return Err(format!("Expected strictly silent gap, got max_abs={gap_max_abs}").into());
    }

    // 3. Determinism check (second full auto-reconstruct)
    let bundle2_path = work.join("bundle2.json");
    let second_wav = work.join("second.wav");
    let bundle2_s = bundle2_path.to_str().ok_or("Non-UTF8 bundle2 path")?;
    let second_s = second_wav.to_str().ok_or("Non-UTF8 second wav path")?;
    let j2 = run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "auto-reconstruct",
            input_wav_s,
            bundle2_s,
            second_s,
        ],
    )?;
    if j1.get("output_sha256") != j2.get("output_sha256") {
        return Err("auto-reconstruct is not deterministic across fresh processes!".into());
    }
    let bundle_bytes_vec = std::fs::read(&bundle_path)?;
    if bundle_bytes_vec != std::fs::read(&bundle2_path)? {
        return Err("bundle.json bytes differ across repeated auto-reconstruct runs!".into());
    }

    // 4. Empty bundle renders exact silence
    let empty_json = work.join("empty.json");
    let empty_wav = work.join("empty.wav");
    let empty_payload = serde_json::json!({
        "schema_version": 1,
        "source_free": true,
        "sample_rate": rate,
        "total_samples": 1024,
        "discovery_mode": "blind_autonomous_rms_autocorr",
        "events": [],
    });
    std::fs::write(&empty_json, serde_json::to_vec(&empty_payload)?)?;
    run_fresh_qa_checked(
        exe,
        &[
            "measured-harmonics",
            "render-bundle",
            empty_json.to_str().ok_or("Non-UTF8 empty json")?,
            empty_wav.to_str().ok_or("Non-UTF8 empty wav")?,
        ],
    )?;
    let (r_e, s_e) = read_mono_wav_f32(&empty_wav)?;
    if r_e != rate || s_e.len() != 1024 || s_e.iter().any(|&v| v != 0.0) {
        return Err("Empty bundle did not render 1,024 samples of exact 0.0 silence".into());
    }

    // 5. Negative bundle & unknown-flag rejections
    let valid_bundle: serde_json::Value = serde_json::from_slice(&bundle_bytes_vec)?;
    let mut mutated_specs: Vec<(&'static str, String)> = Vec::new();
    mutated_specs.push(("invalid_json", "{not valid json".to_string()));
    {
        let mut v = valid_bundle.clone();
        v["schema_version"] = serde_json::json!(99);
        mutated_specs.push(("bad_schema", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["source_free"] = serde_json::json!(false);
        mutated_specs.push(("source_free_false", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["sample_rate"] = serde_json::json!(0);
        mutated_specs.push(("sample_rate_zero", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["total_samples"] = serde_json::json!((rate as u64) * 3601);
        mutated_specs.push(("oversized_total_samples", serde_json::to_string(&v)?));
    }
    {
        let mut v = valid_bundle.clone();
        v["discovery_mode"] = serde_json::json!("   ");
        mutated_specs.push(("empty_discovery_mode", serde_json::to_string(&v)?));
    }
    if valid_bundle
        .get("events")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|arr| !arr.is_empty())
    {
        let mut ev_mismatch = valid_bundle.clone();
        ev_mismatch["events"][0]["sample_rate"] = serde_json::json!(48_000);
        mutated_specs.push(("event_rate_mismatch", serde_json::to_string(&ev_mismatch)?));

        let mut ev_bad_ts = valid_bundle.clone();
        ev_bad_ts["events"][0]["frames"][0]["t_s"] = serde_json::json!(-1.0);
        mutated_specs.push((
            "negative_frame_timestamp",
            serde_json::to_string(&ev_bad_ts)?,
        ));
    }

    let mut neg_map = serde_json::Map::new();
    for (name, payload) in &mutated_specs {
        let bad_p = work.join(format!("bad_{name}.json"));
        let bad_w = work.join(format!("bad_{name}.wav"));
        std::fs::write(&bad_p, payload.as_bytes())?;
        let out = run_fresh_qa_subcommand(
            exe,
            &[
                "measured-harmonics",
                "render-bundle",
                bad_p.to_str().ok_or("Non-UTF8 bad json")?,
                bad_w.to_str().ok_or("Non-UTF8 bad wav")?,
            ],
        )?;
        if out.status.success() {
            return Err(format!("Negative case '{name}' unexpectedly succeeded!").into());
        }
        if bad_w.exists() {
            return Err(format!("Negative case '{name}' unexpectedly wrote output WAV!").into());
        }
        neg_map.insert(
            (*name).to_string(),
            serde_json::Value::String("REJECTED".to_string()),
        );
    }

    let bad_flag_wav = work.join("bad_flag.wav");
    let bad_flag = run_fresh_qa_subcommand(
        exe,
        &[
            "measured-harmonics",
            "render-bundle",
            iso_bundle_s,
            bad_flag_wav.to_str().ok_or("Non-UTF8 bad flag wav")?,
            "--bogus",
        ],
    )?;
    if bad_flag.status.success() {
        return Err("Unknown flag '--bogus' unexpectedly succeeded!".into());
    }
    neg_map.insert(
        "unknown_flag".to_string(),
        serde_json::Value::String("REJECTED".to_string()),
    );

    // 6. Controlled 4-way (static/dynamic x texture off/on) on Note 1 [0.06..0.56s]
    let note1_wav = work.join("note1.wav");
    let n1_end = ((0.60 * f64::from(rate)).round() as usize).min(fixture.len());
    let note1_ref = &fixture[..n1_end];
    write_mono_pcm16_from_f64(&note1_wav, rate, note1_ref)?;
    let ref_cent = simple_centroid_hz(note1_ref, rate);
    let note1_s = note1_wav.to_str().ok_or("Non-UTF8 note1 wav")?;

    let mut four_way = serde_json::Map::new();
    let mut distinct_hashes = std::collections::BTreeSet::new();
    let specs: &[(&str, &[&str])] = &[
        ("static_no_tex", &["--static-harmonics", "--no-texture"]),
        ("static_tex", &["--static-harmonics"]),
        ("dynamic_no_tex", &["--no-texture"]),
        ("dynamic_tex", &[]),
    ];
    for (label, extra) in specs {
        let c_p = work.join(format!("fw_{label}.json"));
        let w_p = work.join(format!("fw_{label}.wav"));
        let c_s = c_p.to_str().ok_or("Non-UTF8 4-way json")?;
        let w_s = w_p.to_str().ok_or("Non-UTF8 4-way wav")?;
        let mut cmd_args = vec![
            "measured-harmonics",
            "analyze-render",
            note1_s,
            c_s,
            w_s,
            "--f0",
            "220.0",
            "--start",
            "0.06",
            "--end",
            "0.56",
            "--adaptive-window",
            "--follow-pitch",
            "--compact",
        ];
        cmd_args.extend_from_slice(extra);
        let j_fw = run_fresh_qa_checked(exe, &cmd_args)?;
        let sha = j_fw
            .get("output_sha256")
            .and_then(serde_json::Value::as_str)
            .ok_or("Missing output_sha256 in analyze-render response")?
            .to_string();
        distinct_hashes.insert(sha.clone());
        let (_, s_fw_f32) = read_mono_wav_f32(&w_p)?;
        let s_fw: Vec<f64> = s_fw_f32.into_iter().map(f64::from).collect();
        four_way.insert(
            (*label).to_string(),
            serde_json::json!({
                "output_sha256": sha,
                "rms": round_places(slice_rms_f64(&s_fw), 6),
                "mid_centroid_hz": round_places(simple_centroid_hz(&s_fw, rate), 1),
            }),
        );
    }
    if distinct_hashes.len() != 4 {
        return Err(format!(
            "Expected 4 distinct outputs for 4-way control, got {} ({distinct_hashes:?})",
            distinct_hashes.len()
        )
        .into());
    }

    let bundle_bytes = bundle_bytes_vec.len();
    let report = serde_json::json!({
        "schema_version": 1,
        "evidence_class": "synthetic_software_evidence_only",
        "status": "PASS",
        "implementation": "pure_native_rust_vectracraft_qa",
        "note": "Deterministic synthetic 2-note string fixture only. Does NOT establish real-world acoustic proof, Rev 23 completion, or V18 human listening.",
        "fixture": {
            "sample_rate": rate,
            "duration_s": dur_s,
            "samples": fixture.len(),
            "notes": "220.0 Hz [0.06..0.56s], silence gap [0.56..0.96s], 329.63 Hz [0.96..1.50s]",
            "note1_mid_centroid_hz": round_places(ref_cent, 1),
        },
        "blind_replay": {
            "events_count": j1.get("events_count").cloned().unwrap_or(serde_json::Value::Null),
            "auto_reconstruct_sha256": j1.get("output_sha256").cloned().unwrap_or(serde_json::Value::Null),
            "isolated_replay_sha256": j_rep.get("output_sha256").cloned().unwrap_or(serde_json::Value::Null),
            "second_run_sha256": j2.get("output_sha256").cloned().unwrap_or(serde_json::Value::Null),
            "wav_file_sha256_match": true,
            "samples_bit_identical": true,
            "gap_max_abs": f64::from(gap_max_abs),
            "empty_bundle_exact_silence": true,
            "cue_bytes": bundle_bytes,
            "cue_bytes_per_s": round_places((bundle_bytes as f64) / dur_s.max(1.0e-6), 1),
            "auto_reconstruct_ms": round_places(auto_ms, 2),
            "isolated_replay_ms": round_places(replay_ms, 2),
        },
        "negative_rejections": serde_json::Value::Object(neg_map),
        "controlled_4way_synthetic_only": serde_json::Value::Object(four_way),
    });

    let serialized = format!("{}\n", serde_json::to_string_pretty(&report)?);
    if let Some(out_p) = json_out {
        write_bytes_atomic(out_p, serialized.as_bytes())?;
    }
    print!("{serialized}");
    Ok(())
}
