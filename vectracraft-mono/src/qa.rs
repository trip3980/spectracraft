// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0
//! Rust-only engineering measurements and pipeline QA orchestrators.
//! Pure metrics, WAV I/O, spectrogram, and continuation kernels are re-exported from `vx-qa`.
use crate::Result;
use std::path::Path;
pub use vx_qa::qa::*;

const MAX_QA_JSON_BYTES: usize = 16 * 1024 * 1024;

fn read_bounded_json_bytes(path: &Path, max_bytes: usize, label: &str) -> Result<Vec<u8>> {
    use std::io::Read as _;
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(format!("{label} must be a regular file").into());
    }
    if meta.len() > max_bytes as u64 {
        return Err(format!(
            "{label} exceeds {} MiB safety limit",
            max_bytes / (1024 * 1024)
        )
        .into());
    }
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::with_capacity((meta.len() as usize).min(max_bytes));
    file.take(max_bytes as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max_bytes {
        return Err(format!(
            "{label} exceeds {} MiB safety limit",
            max_bytes / (1024 * 1024)
        )
        .into());
    }
    Ok(bytes)
}

fn validate_voicing_controls_finite(v: &crate::reperform::VoicingControls) -> Result<()> {
    if !v.profile_guidance_strength.is_finite()
        || !(0.0..=1.0).contains(&v.profile_guidance_strength)
    {
        return Err("VoicingControls.profile_guidance_strength must be finite in 0.0..=1.0".into());
    }
    if let Some(nr) = v.noise_reduction_override {
        if !nr.is_finite() || !(0.0..=1.0).contains(&nr) {
            return Err(
                "VoicingControls.noise_reduction_override must be finite in 0.0..=1.0".into(),
            );
        }
    }
    if let Some(shf) = v.smooth_hf_override {
        if !shf.is_finite() || !(0.0..=1.0).contains(&shf) {
            return Err("VoicingControls.smooth_hf_override must be finite in 0.0..=1.0".into());
        }
    }
    Ok(())
}

/// Replays the retired local-gap corpus and fixed stress grids without decoding
/// through external tools. Targets are erased before fitting; originals score only.
pub fn gap_corpus(root: &Path) -> Result<serde_json::Value> {
    let flute_path = root.join("Iowa flute - original then regenerated.wav");
    let vocal_path = root.join("vocals.wav");
    let flute_bytes = std::fs::read(&flute_path)?;
    let vocal_bytes = std::fs::read(&vocal_path)?;
    let (sf, f) = read_audio(&flute_path)?;
    let (sv, v) = read_audio(&vocal_path)?;
    if sf.sample_rate != 44100
        || sf.channels != 1
        || f.len() < 256896
        || sv.channels != 2
        || sv.sample_rate != 48000
        || v.len() < 60 * 48000 * 2
    {
        return Err("Retired corpus source layout does not match expected fixtures".into());
    }
    let f = &f[..256896];
    let vocal = &v[40 * 48000 * 2..50 * 48000 * 2];
    let stress_v = &v[50 * 48000 * 2..60 * 48000 * 2];
    let mut rows = Vec::new();
    let mut measure = |name: &str,
                       x: &[f32],
                       rate: u32,
                       ch: usize,
                       time: f64,
                       ms: f64,
                       mode: &str|
     -> Result<()> {
        let a = (time * rate as f64).round_ties_even() as usize;
        let b = a + (ms * rate as f64 / 1000.).round_ties_even() as usize;
        if b > x.len() / ch {
            return Err("Corpus window exceeds source".into());
        }
        let mut broken = x.to_vec();
        if mode != "intact" {
            broken[a * ch..b * ch].fill(0.);
        }
        let (y, status) = crate::gap::fill(&broken, rate, ch, a, b, mode != "unmarked");
        if y[..a * ch] != broken[..a * ch]
            || y[b * ch..] != broken[b * ch..]
            || (status != "filled" && y != broken)
        {
            return Err("Gap preservation regression".into());
        }
        let energy = |z: &[f32]| z.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        let before = energy(
            &broken[a * ch..b * ch]
                .iter()
                .zip(&x[a * ch..b * ch])
                .map(|(a, b)| a - b)
                .collect::<Vec<_>>(),
        );
        let after = energy(
            &y[a * ch..b * ch]
                .iter()
                .zip(&x[a * ch..b * ch])
                .map(|(a, b)| a - b)
                .collect::<Vec<_>>(),
        );
        rows.push(serde_json::json!({"case":name,"time_s":time,"ms":ms,"channels":ch,"decision":status,"error_reduction_db":(before>1e-16).then(||10.*(before/after.max(1e-16)).log10())}));
        Ok(())
    };
    for t in [0.45, 0.8, 1.2, 1.55, 3.2, 4.2] {
        for ms in [0.5, 2., 4.] {
            measure("Iowa flute vibrato", f, 44100, 1, t, ms, "gap")?;
        }
    }
    for t in [0.98, 1.49, 2.19, 3.47, 4.4, 5.16, 6.63, 8.2] {
        for ms in [0.5, 2.] {
            measure("stereo vocal excerpt", vocal, 48000, 2, t, ms, "gap")?;
        }
    }
    measure("intact flute control", f, 44100, 1, 0.8, 2., "intact")?;
    measure("unmarked flute control", f, 44100, 1, 0.8, 2., "unmarked")?;
    // Fixed synthetic transient; deterministic Rust PRNG, not NumPy stream equivalence.
    let mut seed = 457u64;
    let drum: Vec<_> = (0..48000)
        .map(|i| {
            let t = i as f64 / 48000.;
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let noise = (seed >> 11) as f64 / (1u64 << 53) as f64 * 2. - 1.;
            let d = (t - 0.35).max(0.);
            if t < 0.35 {
                0.
            } else {
                (noise * (-15. * d).exp() * 0.0866
                    + 0.23 * (-22. * d).exp() * (std::f64::consts::TAU * 183. * d).sin())
                    as f32
            }
        })
        .collect();
    for ms in [12., 2.] {
        measure(
            "synthetic noisy transient",
            &drum,
            48000,
            1,
            0.35,
            ms,
            "gap",
        )?;
    }
    for i in 0..32 {
        for ms in [0.5, 2., 4.] {
            measure(
                "stress flute",
                f,
                44100,
                1,
                0.17 + i as f64 * 0.17,
                ms,
                "gap",
            )?;
        }
    }
    for i in 0..36 {
        for ms in [0.5, 2., 4.] {
            measure(
                "stress stereo vocal",
                stress_v,
                48000,
                2,
                0.19 + i as f64 * 0.265,
                ms,
                "gap",
            )?;
        }
    }
    if std::fs::read(&flute_path)? != flute_bytes || std::fs::read(&vocal_path)? != vocal_bytes {
        return Err("Source files changed during corpus run".into());
    }
    let filled = rows.iter().filter(|r| r["decision"] == "filled").count();
    let worse = rows
        .iter()
        .filter(|r| {
            r["decision"] == "filled" && r["error_reduction_db"].as_f64().is_some_and(|v| v < 0.)
        })
        .count();
    if worse > 0
        || rows.iter().any(|r| {
            r["decision"] == "filled"
                && (r["case"].as_str().unwrap_or("").ends_with("control")
                    || r["case"].as_str().unwrap_or("").starts_with("synthetic")
                    || r["error_reduction_db"].as_f64().is_none_or(|v| v <= 0.))
        })
    {
        return Err("Frozen gap corpus acceptance failed".into());
    }
    Ok(
        serde_json::json!({"flute_sha256":crate::digest::sha256(&flute_bytes),"vocals_sha256":crate::digest::sha256(&vocal_bytes),"sources_unchanged":true,"total":rows.len(),"filled":filled,"worse_accepted":worse,"synthetic_rng":"Rust uniform, not NumPy Gaussian stream","rows":rows}),
    )
}

pub fn engineering_checks(path: &Path) -> Result<serde_json::Value> {
    let (s, x) = read_audio(path)?;
    if s.channels != 2 || s.sample_rate != 48000 || x.len() != 15947292 * 2 {
        return Err("Expected original 48 kHz, 15947292-frame stereo vocal fixture".into());
    }
    let mut clean = vec![0.; 96000];
    for i in 0..480 {
        clean[48000 + i] = ((std::f64::consts::TAU * 3000. * i as f64 / 48000.).sin()
            * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 479.).cos()))
            as f32;
    }
    let mut planted = clean.clone();
    for i in 0..480 {
        planted[47040 + i] = 0.1 * clean[48000 + i];
    }
    let ratio = pre_onset_ratio(&planted, 48000, 960, 480)?.ok_or("Missing planted energy")?;
    let scaled: Vec<_> = planted.iter().map(|v| v * 0.5).collect();
    let gain_invariant =
        pre_onset_ratio(&scaled, 48000, 960, 480)?.is_some_and(|v| (v - ratio).abs() < 1e-6);
    if (ratio + 20.).abs() > 1e-5
        || !gain_invariant
        || planted[48000..] != clean[48000..]
        || pre_onset_ratio(&clean, 48000, 960, 480)?.is_some()
    {
        return Err("Pre-onset control failed".into());
    }
    Ok(
        serde_json::json!({"sample_rate":s.sample_rate,"channels":s.channels,"full":stereo(&x)?,"excerpt_40_to_50":stereo(&x[40*48000*2..50*48000*2])?,"synthetic_pre_onset_control":{"clean":"zero pre-onset energy","planted_db_relative_to_attack":ratio,"unchanged_attack":true,"same_ratio_after_gain_change":gain_invariant}}),
    )
}

pub fn flute_layers(input: &Path) -> Result<serde_json::Value> {
    let before = std::fs::read(input)?;
    let (spec, all) = read_audio(input)?;
    let n = 256896;
    if spec.sample_rate != 44100
        || spec.channels != 1
        || all.len() != 2 * n + 44100
        || all[n..n + 44100].iter().any(|v| *v != 0.)
    {
        return Err("Unexpected original/regenerated flute layout".into());
    }
    let x = &all[..n];
    let base = crate::harmonic::analyze(x, 44100, crate::harmonic::Profile::FluteReference)?;
    let baseline = crate::harmonic::render(&base, 734, false, false)?.mix();
    let packet = crate::edge::analyze(
        x,
        44100,
        crate::edge::Options {
            profile: crate::harmonic::Profile::FluteReference,
            ..Default::default()
        },
    )?;
    let mut seeds = serde_json::Map::new();
    for seed in [734, 927, 1229] {
        eprintln!("Flute resonance acceptance seed {seed}");
        let y = crate::edge::render(&packet, seed, false, false)?.mix();
        seeds.insert(seed.to_string(), crate::metrics::criteria(x, &y, &base)?);
    }
    let rendered = crate::workspace::render(&packet, 734)?;
    let normal: Vec<_> = (0..n)
        .map(|i| rendered.stems[0][i] + rendered.stems[1][i] + rendered.stems[2][i])
        .collect();
    let accent = rendered.mix(&Default::default())?;
    let (control, onsets) = crate::workspace::breath_control(&packet.base);
    let outside_equal = (0..n)
        .filter(|&i| crate::dsp::interp(&control, i as f64 / 128.) == 0.)
        .all(|i| accent[i] == normal[i]);
    if std::fs::read(input)? != before {
        return Err("Flute source changed".into());
    }
    Ok(
        serde_json::json!({"source_sha256":crate::digest::sha256(&before),"source_unchanged":true,"tracks":packet.tracks.len(),"before":crate::metrics::criteria(x,&baseline,&base)?,"seeds":seeds,"breath_onsets":onsets,"accent_unchanged_outside_gesture":outside_equal,"accent_full_excerpt_rms_delta_db":20.*((accent.iter().map(|v|(*v as f64).powi(2)).sum::<f64>()/normal.iter().map(|v|(*v as f64).powi(2)).sum::<f64>()).sqrt()).log10()}),
    )
}

fn flute_fixture(input: &Path) -> Result<Vec<f32>> {
    let (s, x) = read_audio(input)?;
    if s.sample_rate != 44100 || s.channels != 1 || x.len() != 557892 {
        return Err("Unexpected flute fixture".into());
    }
    Ok(x[..256896].to_vec())
}
/// One periodic-Hann Welch segment zero-padded to 65536, matching ridge QA.
fn ridge_contrast(x: &[f32], a: f64, b: f64, hz: f64) -> f64 {
    if x.is_empty() || !a.is_finite() || !b.is_finite() || !hz.is_finite() || a >= b {
        return 0.0;
    }
    let lo = ((a * 44100.).round().max(0.0) as usize).min(x.len());
    let hi = ((b * 44100.).round().max(0.0) as usize).min(x.len());
    if hi <= lo {
        return 0.0;
    }
    let x = &x[lo..hi];
    let n = x.len();
    let mean = x.iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let w: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let centered: Vec<_> = x.iter().map(|v| *v as f64 - mean).collect();
    let p = crate::dsp::spectrum(&centered, &w, 65536);
    let mut background = Vec::new();
    let mut peak = 0_f64;
    for (k, v) in p.iter().enumerate() {
        let d = (k as f64 * 44100. / 65536. - hz).abs();
        if d < 18. {
            peak = peak.max(v * v);
        }
        if d > 28. && d < 120. {
            background.push(v * v);
        }
    }
    10. * (peak / crate::dsp::median(&background).max(1e-20)).log10()
}
pub fn flute_faint(input: &Path) -> Result<serde_json::Value> {
    use crate::{edge, harmonic, metrics};
    let bytes = std::fs::read(input)?;
    let x = flute_fixture(input)?;
    let options = edge::Options {
        profile: harmonic::Profile::FluteReference,
        ..Default::default()
    };
    let base = edge::analyze(&x, 44100, options)?;
    let enhanced = edge::analyze(
        &x,
        44100,
        edge::Options {
            faint: true,
            ..options
        },
    )?;
    let mut seeds = Vec::new();
    let mut passed = true;
    let mut comparisons = Vec::new();
    for seed in [734, 927, 1229] {
        let before = edge::render(&base, seed, false, false)?.mix();
        let after = edge::render(&enhanced, seed, false, false)?.mix();
        let markers = metrics::landmarks(&before, 44100);
        let new_markers = metrics::landmarks(&after, 44100);
        let max = markers
            .iter()
            .filter_map(|(k, a)| a.zip(new_markers[k]).map(|(a, b)| (a - b).abs()))
            .fold(0., f64::max);
        let tail = before[(5.49 * 44100.) as usize..] == after[(5.49 * 44100.) as usize..];
        passed &= tail && max <= 4.1;
        seeds.push(
            serde_json::json!({"seed":seed,"last_tail_identical":tail,"max_timing_delta_ms":max}),
        );
        if seed == 734 {
            for (a, b, hz) in [(0.80, 1.02, 1552.), (1.35, 1.57, 1539.), (2., 2.22, 1550.)] {
                let old = ridge_contrast(&before, a, b, hz);
                let new = ridge_contrast(&after, a, b, hz);
                if a == 1.35 {
                    passed &= new - old > 3.;
                }
                comparisons.push(serde_json::json!({"span_s":[a,b],"hz":hz,"original_db":ridge_contrast(&x,a,b,hz),"before_db":old,"after_db":new}));
            }
        }
    }
    passed &= std::fs::read(input)? == bytes;
    Ok(
        serde_json::json!({"passed":passed,"source_unchanged":std::fs::read(input)?==bytes,"new_tracks":enhanced.tracks.len()-base.tracks.len(),"comparisons":comparisons,"seeds":seeds}),
    )
}

pub fn flute_cutoffs(input: &Path) -> Result<serde_json::Value> {
    use crate::continuation::{extract, generate};
    let bytes = std::fs::read(input)?;
    let x = flute_fixture(input)?;
    let mut rows = Vec::new();
    for cut in [5.40_f64, 5.44, 5.47, 5.49, 5.51, 5.53, 5.55, 5.57] {
        let i = (cut * 44100.).round() as usize;
        let modes = extract(&x[..i], 44100)?;
        let y = generate(&modes, 44100, 0.12, 714, true)?;
        let held = generate(&modes, 44100, 0.12, 714, false)?;
        let r = &x[i..i + y.len()];
        let mut seeds = Vec::new();
        for seed in [714, 911, 1703] {
            seeds.push(continuation_score(
                r,
                &generate(&modes, 44100, 0.12, seed, true)?,
                44100,
            )?);
        }
        rows.push(serde_json::json!({"cut_seconds":cut,"modes":modes,"continuation":continuation_score(r,&y,44100)?,"constant_hold":continuation_score(r,&held,44100)?,"first_30ms":continuation_score(&r[..1323],&y[..1323],44100)?,"seed_controls":seeds}));
    }
    if bytes != std::fs::read(input)? {
        return Err("Source changed".into());
    }
    Ok(serde_json::json!({"source_unchanged":true,"cuts":rows}))
}
pub fn flute_trace(input: &Path) -> Result<serde_json::Value> {
    let x = flute_fixture(input)?;
    let p = crate::edge::analyze(
        &x,
        44100,
        crate::edge::Options {
            profile: crate::harmonic::Profile::FluteReference,
            ..Default::default()
        },
    )?;
    let s = crate::edge::render(&p, 734, false, false)?;
    let mix = s.mix();
    let mut rows = Vec::new();
    for (a, b) in [
        (0.40, 0.75),
        (0.8, 2.45),
        (2.7, 3.55),
        (3.7, 5.35),
        (5.48, 5.8),
    ] {
        let lo = (a * 44100.) as usize;
        let hi = (b * 44100.) as usize;
        rows.push(serde_json::json!({"span_s":[a,b],"reference":crate::metrics::peaks(&x[lo..hi],44100)?,"mix":crate::metrics::peaks(&mix[lo..hi],44100)?,"pitch":crate::metrics::peaks(&s.tone[lo..hi],44100)?,"ring":crate::metrics::peaks(&s.ring[lo..hi],44100)?,"texture":crate::metrics::peaks(&s.texture[lo..hi],44100)?}));
    }
    Ok(serde_json::json!(rows))
}

pub fn cue_passes(input: &Path, out: &Path) -> Result<serde_json::Value> {
    let before = std::fs::read(input)?;
    let (s, x) = read_audio(input)?;
    if s.sample_rate != 48000 || s.channels != 2 || x.len() < 50 * 48000 * 2 {
        return Err("Expected original stereo vocal source".into());
    }
    let mono: Vec<_> = x[40 * 48000 * 2..50 * 48000 * 2]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| (v[0] + v[1]) * 0.5)
        .collect();
    let packet = crate::cue_passes::analyze(&mono, 48000)?;
    let second = crate::cue_passes::analyze(&mono, 48000)?;
    if packet.piles != second.piles || packet.pitch != second.pitch {
        return Err("Nondeterministic cue analysis".into());
    }
    let stems = crate::cue_passes::render(&packet)?;
    let full: Vec<_> = (0..mono.len())
        .map(|i| stems.iter().map(|s| s[i]).sum::<f64>())
        .collect();
    let rms = |v: &[f64]| crate::dsp::rms(v);
    let target = rms(&full);
    let mut waves = vec![
        ("all-cues", full.clone()),
        ("anchors-only", stems[0].clone()),
    ];
    for (i, name) in [
        (1, "without-supported"),
        (2, "without-faint"),
        (3, "without-unresolved"),
    ] {
        waves.push((
            name,
            full.iter().zip(&stems[i]).map(|(a, b)| a - b).collect(),
        ));
    }
    let mut gainrows = serde_json::Map::new();
    for (name, y) in &mut waves {
        let gain = target / rms(y).max(1e-15);
        gainrows.insert((*name).into(), (20. * gain.log10()).into());
        for v in y {
            *v *= gain;
        }
    }
    let headroom = (0.90
        / waves
            .iter()
            .flat_map(|(_, y)| y)
            .map(|v| v.abs())
            .fold(0., f64::max))
    .min(1.);
    std::fs::create_dir(out)?;
    for (name, y) in waves {
        let scaled: Vec<f32> = y.into_iter().map(|v| (v * headroom) as f32).collect();
        write_float_wav_unscaled(48000, &scaled, &out.join(format!("{name}.wav")))?;
    }
    write_new(
        &out.join("analysis.json"),
        serde_json::to_string(&packet)?.as_bytes(),
    )?;
    let mut piles = serde_json::Map::new();
    for (pile, name) in ["anchors", "supported", "faint", "unresolved"]
        .iter()
        .enumerate()
    {
        let mut total = 0.;
        let mut selected = 0.;
        let mut ratios = Vec::new();
        for (lo, hi) in [
            (0., 2000.),
            (2000., 4000.),
            (4000., 10000.),
            (10000., 20000.),
        ] {
            let (mut sum, mut part) = (0., 0.);
            for (i, row) in packet.magnitudes.iter().enumerate() {
                for (k, v) in row.iter().enumerate() {
                    let hz = k as f64 * 48000. / 2048.;
                    if hz >= lo && hz < hi {
                        sum += v * v;
                        if packet.piles[i][k] as usize == pile {
                            part += v * v;
                        }
                    }
                }
            }
            ratios.push(100. * part / sum.max(1e-15));
        }
        for (i, row) in packet.magnitudes.iter().enumerate() {
            for (k, v) in row.iter().enumerate() {
                total += v * v;
                if packet.piles[i][k] as usize == pile {
                    selected += v * v;
                }
            }
        }
        piles.insert((*name).into(),serde_json::json!({"spectral_energy_pct":100.*selected/total,"share_of_band_energy_pct":ratios,"difference_if_omitted_db_relative_to_full":20.*(rms(&stems[pile]).max(1e-15)/target).log10()}));
    }
    if before != std::fs::read(input)? {
        return Err("Vocal source changed".into());
    }
    Ok(
        serde_json::json!({"clip_s":[40,50],"sample_rate":48000,"channel_mode":"explicit stereo mean","piles":piles,"rms_adjustment_db":gainrows,"listening_peak_safety_gain":headroom,"source_unchanged":true,"shared_phase_exact_ablations":true}),
    )
}

pub fn gesture(input: &Path, out: &Path) -> Result<serde_json::Value> {
    let bytes = std::fs::read(input)?;
    let x = flute_fixture(input)?;
    let p = crate::edge::analyze(
        &x,
        44100,
        crate::edge::Options {
            profile: crate::harmonic::Profile::FluteReference,
            ..Default::default()
        },
    )?;
    let rendered = crate::workspace::render(&p, 734)?;
    let normal: Vec<_> = (0..x.len())
        .map(|i| rendered.stems[0][i] + rendered.stems[1][i] + rendered.stems[2][i])
        .collect();
    let accent = rendered.mix(&Default::default())?;
    let (control, onsets) = crate::workspace::breath_control(&p.base);
    let noise = crate::harmonic::render_inner(&p.base, 734, false, false, false)?.texture;
    let breath = crate::dsp::bandpass(
        &noise.iter().map(|v| *v as f64).collect::<Vec<_>>(),
        44100,
        1000.,
        8000.,
        3,
    );
    let marks = crate::metrics::landmarks(&normal, 44100);
    let changed = crate::metrics::landmarks(&accent, 44100);
    let max = marks
        .iter()
        .filter_map(|(k, v)| v.zip(changed[k]).map(|(a, b)| (a - b).abs()))
        .fold(0., f64::max);
    let mut rows = Vec::new();
    for onset in &onsets {
        let lo = (((onset - 0.075).max(0.0) * 44100.) as usize).min(x.len());
        let hi = (((onset + 0.075).max(0.0) * 44100.) as usize).min(x.len());
        if hi <= lo {
            continue;
        }
        let delta: Vec<_> = rendered.stems[3][lo..hi]
            .iter()
            .map(|v| *v as f64)
            .collect();
        let baseline: Vec<_> = normal[lo..hi].iter().map(|v| *v as f64).collect();
        let added: Vec<_> = breath[lo..hi]
            .iter()
            .zip(&delta)
            .map(|(a, b)| a + b)
            .collect();
        let db = |a: f64, b: f64| 20. * (a.max(1e-20) / b.max(1e-20)).log10();
        rows.push(serde_json::json!({"entrance_seconds":onset,"added_breath_relative_to_local_baseline_db":db(crate::dsp::rms(&delta),crate::dsp::rms(&baseline)),"generated_breath_carrier_rms_change_db":db(crate::dsp::rms(&added),crate::dsp::rms(&breath[lo..hi])),"peak_local_gain_command_db":7.*(lo..hi).map(|i|crate::dsp::interp(&control,i as f64/128.)).fold(0.,f64::max)}));
    }
    let energy = |v: &[f32]| v.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let rms = 10. * (energy(&accent).max(1e-20) / energy(&normal).max(1e-20)).log10();
    let unchanged = (0..x.len())
        .filter(|&i| crate::dsp::interp(&control, i as f64 / 128.) == 0.)
        .all(|i| normal[i] == accent[i]);
    let passed = onsets.len() == 2
        && control.iter().copied().fold(0., f64::max) > 0.20
        && unchanged
        && max <= 4.1
        && rms.abs() < 0.15
        && bytes == std::fs::read(input)?;
    if !passed {
        return Err("Frozen gesture gates failed".into());
    }
    let peak = normal
        .iter()
        .chain(&accent)
        .map(|v| v.abs())
        .fold(0_f32, f32::max);
    let common = if peak > 1e-12 {
        (0.88 / peak).min(1.)
    } else {
        1.
    };
    let pcm_i16: Vec<i16> = normal
        .iter()
        .copied()
        .chain(std::iter::repeat_n(0., 37485))
        .chain(accent.iter().copied())
        .map(|v| (v * common * 32767.).round_ties_even() as i16)
        .collect();
    write_wav_new_i16(44100, &pcm_i16, out)?;
    let (_, pcm) = read_audio(out)?;
    if (0..x.len())
        .filter(|&i| crate::dsp::interp(&control, i as f64 / 128.) == 0.)
        .any(|i| pcm[i] != pcm[x.len() + 37485 + i])
    {
        return Err("Quantized gesture comparison changed outside gate".into());
    }
    Ok(
        serde_json::json!({"passed":true,"entrances":rows,"max_timing_delta_ms":max,"full_excerpt_rms_delta_db":rms,"same_outside_gesture":true,"source_unchanged":true,"common_gain":common,"second_take_start_sec":(x.len()+37485) as f64/44100.,"listening_verdict":"not assessed"}),
    )
}

pub fn cutoff_export(input: &Path, out: &Path) -> Result<serde_json::Value> {
    let report = flute_cutoffs(input)?;
    std::fs::create_dir(out)?;
    for row in report["cuts"].as_array().ok_or("Missing cut report")? {
        let modes: Vec<crate::continuation::Mode> = serde_json::from_value(row["modes"].clone())?;
        if !modes.is_empty() {
            let y = crate::continuation::generate(&modes, 44100, 0.12, 714, true)?;
            crate::write_wav(
                44100,
                &y,
                &out.join(format!(
                    "predicted-tail-{:.2}.wav",
                    row["cut_seconds"].as_f64().ok_or("Missing cut_seconds")?
                )),
            )?;
        }
    }
    write_new(
        &out.join("cutoff-results.json"),
        serde_json::to_string_pretty(&report)?.as_bytes(),
    )?;
    Ok(report)
}
pub fn faint_export(input: &Path, out: &Path) -> Result<serde_json::Value> {
    let report = flute_faint(input)?;
    if report["passed"] != true {
        return Err("Frozen faint acceptance failed".into());
    }
    let x = flute_fixture(input)?;
    let base = crate::edge::Options {
        profile: crate::harmonic::Profile::FluteReference,
        ..Default::default()
    };
    let before =
        crate::edge::render(&crate::edge::analyze(&x, 44100, base)?, 734, false, false)?.mix();
    let after = crate::edge::render(
        &crate::edge::analyze(
            &x,
            44100,
            crate::edge::Options {
                faint: true,
                ..base
            },
        )?,
        734,
        false,
        false,
    )?
    .mix();
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let target = energy(&before);
    let mut combo = Vec::new();
    for wave in [&x, &before, &after] {
        if !combo.is_empty() {
            combo.extend(std::iter::repeat_n(0., 35280));
        }
        let wave_energy = energy(wave);
        let gain = if wave_energy > 1e-20 {
            (target / wave_energy).sqrt()
        } else {
            1.0
        };
        combo.extend(wave.iter().map(|v| (*v as f64 * gain) as f32));
    }
    let combo_peak = combo.iter().map(|v| v.abs()).fold(0_f32, f32::max);
    let gain = if combo_peak > 1e-12 {
        (0.97 / combo_peak).min(1.)
    } else {
        1.
    };
    for v in &mut combo {
        *v *= gain;
    }
    crate::write_wav(44100, &combo, out)?;
    Ok(report)
}

/// Compare two mono WAVs of equal rate and length with the independent pitch checker.
pub fn guitar_pitch_check(
    reference_path: &Path,
    candidate_path: &Path,
    start_s: f64,
    end_s: f64,
) -> Result<serde_json::Value> {
    let (sr, r) = read_audio(reference_path)?;
    let (sc, c) = read_audio(candidate_path)?;
    if sr.channels != 1
        || sc.channels != 1
        || sr.sample_rate != sc.sample_rate
        || r.len() != c.len()
    {
        return Err("Expected matching mono WAVs of identical sample rate and length".into());
    }
    let report = crate::reperform::independent_pitch_check(&r, &c, sr.sample_rate, start_s, end_s)?;
    Ok(serde_json::to_value(report)?)
}

/// Guitar-specific Stage 1 regression harness (`guitar-verify` CLI fixture): verifies source
/// SHA-256 unchanged, extracts guitar cues, verifies bit-identical cue-only rerun, and writes
/// level-matched A/B WAV + report.md. General source-aware callers must use `verify_for_source`.
pub fn guitar_verify(input: &Path, out: &Path) -> Result<serde_json::Value> {
    verify_for_source(input, out, None)
}

/// Validated result of capability-aware Stage 1 cue preparation or reuse (`Step 0 Unification`).
pub struct PreparedSourceCues {
    pub performance: crate::reperform::Performance,
    pub effective_cues_path: std::path::PathBuf,
    pub cues_sha256: String,
    pub source_index: usize,
    pub source_id: String,
    pub capability: crate::reperform::SourceAnalysisCapability,
    pub analyzer_used: &'static str,
    pub reused_existing: bool,
}

/// Shared capability-aware Stage 1 cue preparation/reuse helper used across CLI, Express, and Tauri.
/// Validates `Unsupported` rejection, checks `reusable_analysis_capability()`, enforces
/// `validate_source_free_packet()`, writes atomically via `craft-atomic`, and reloads strictly
/// from serialized cue bytes before returning (zero original PCM retention).
pub fn prepare_or_reuse_source_performance(
    input: &Path,
    source_index: usize,
    out_cues: &Path,
    reuse_cues: Option<&Path>,
    force_reanalyze: bool,
) -> Result<PreparedSourceCues> {
    let sources = crate::studio_catalog::load_source_catalog_from_disk_or_embedded();
    let source_entry = crate::studio_catalog::get_validated_source(&sources, source_index)?;
    let idx = source_index;
    let cap = crate::reperform::source_analysis_capability(source_entry);

    if cap == crate::reperform::SourceAnalysisCapability::Unsupported {
        return Err(format!(
            "Multi-source ensemble '{}' ({}) is outside VectraCraft's single-source Stage 1 scope; select a solo source profile.",
            source_entry.name, source_entry.id
        )
        .into());
    }

    let (spec, samples) = read_audio(input)?;
    if spec.channels != 1 {
        return Err(format!(
            "Expected mono WAV for source analysis, got {} channels",
            spec.channels
        )
        .into());
    }

    if !force_reanalyze {
        if let Some(existing) = reuse_cues.filter(|p| p.exists()) {
            if let Ok(bytes) =
                read_bounded_json_bytes(existing, MAX_QA_JSON_BYTES, "Reuse cue file")
            {
                if let Ok(perf) = serde_json::from_slice::<crate::reperform::Performance>(&bytes) {
                    if perf.rate() == spec.sample_rate
                        && perf.samples() == samples.len()
                        && perf.reusable_analysis_capability() == Some(cap)
                        && perf.validate_source_free_packet().is_ok()
                    {
                        let cues_sha256 = crate::digest::sha256(&bytes);
                        if existing != out_cues {
                            crate::report_export::atomic_write_bytes(out_cues, &bytes)?;
                        }
                        return Ok(PreparedSourceCues {
                            performance: perf,
                            effective_cues_path: out_cues.to_path_buf(),
                            cues_sha256,
                            source_index: idx,
                            source_id: source_entry.id.clone(),
                            capability: cap,
                            analyzer_used: cap.analyzer_label(),
                            reused_existing: true,
                        });
                    }
                }
            }
        }
    }
    let (cues, analyzer_used) =
        crate::reperform::analyze_for_source(&samples, spec.sample_rate, source_entry)?;
    cues.validate_source_free_packet()?;
    let bytes = serde_json::to_vec_pretty(&cues)?;
    let cues_sha256 = crate::digest::sha256(&bytes);
    crate::report_export::atomic_write_bytes(out_cues, &bytes)?;
    let reloaded: crate::reperform::Performance = serde_json::from_slice(&bytes)?;
    Ok(PreparedSourceCues {
        performance: reloaded,
        effective_cues_path: out_cues.to_path_buf(),
        cues_sha256,
        source_index: idx,
        source_id: source_entry.id.clone(),
        capability: cap,
        analyzer_used,
        reused_existing: false,
    })
}

/// Source-aware Stage 1 cue extraction to JSON (`cues.json`) for CLI/HTTP/Tauri production paths (F02).
pub fn analyze_for_source_wav(
    input: &Path,
    source_index: usize,
    out_cues: &Path,
    reuse_guitar_cues: Option<&Path>,
) -> Result<serde_json::Value> {
    let prep = prepare_or_reuse_source_performance(
        input,
        source_index,
        out_cues,
        reuse_guitar_cues,
        false,
    )?;
    Ok(serde_json::json!({
        "source_index": prep.source_index,
        "source_id": prep.source_id,
        "capability": prep.capability,
        "analyzer_used": prep.analyzer_used,
        "reused_existing": prep.reused_existing,
        "note_count": prep.performance.notes().len(),
        "cues_sha256": prep.cues_sha256,
    }))
}

/// Inspect a serialized `Performance` cue file using the canonical Rust note summarizer and
/// transition evidence extractor (`Step 0 Unification`).
pub fn inspect_cues_file(cues_path: &Path) -> Result<serde_json::Value> {
    let bytes = read_bounded_json_bytes(cues_path, MAX_QA_JSON_BYTES, "Cue file")?;
    let cues_sha256 = crate::digest::sha256(&bytes);
    let perf: crate::reperform::Performance = serde_json::from_slice(&bytes)?;
    perf.validate_source_free_packet()?;
    let duration_s = perf.samples() as f64 / f64::from(perf.rate().max(1));
    Ok(serde_json::json!({
        "cues_sha256": cues_sha256,
        "sample_rate": perf.rate(),
        "samples": perf.samples(),
        "duration_s": duration_s,
        "note_count": perf.notes().len(),
        "notes": perf.summarize_notes(),
        "transition_evidence": perf.transition_evidence(),
    }))
}

/// Apply typed `NoteEditPatch` entries to an existing `Performance` cue file, write the patched
/// `cues.json` atomically, synthesize the dry WAV (preserving optional `source_index` & `voicing`),
/// and return canonical hashes + note summaries (`Step 0 Unification`).
pub fn render_patched_cues_wav(
    in_cues: &Path,
    patches_json: &Path,
    out_cues: &Path,
    out_dry_wav: &Path,
    source_index: Option<usize>,
    voicing_json: Option<&Path>,
) -> Result<serde_json::Value> {
    let in_bytes = read_bounded_json_bytes(in_cues, MAX_QA_JSON_BYTES, "Cue file")?;
    let mut perf: crate::reperform::Performance = serde_json::from_slice(&in_bytes)?;
    perf.validate_source_free_packet()?;
    let patch_bytes =
        read_bounded_json_bytes(patches_json, MAX_QA_JSON_BYTES, "Note patches file")?;
    let patches: Vec<crate::reperform::NoteEditPatch> = serde_json::from_slice(&patch_bytes)?;
    if patches.len() > 2_000 {
        return Err("Expected at most 2000 note patches".into());
    }
    perf.apply_note_patches(&patches)?;
    let out_cues_bytes = serde_json::to_vec_pretty(&perf)?;
    let cues_sha256 = crate::digest::sha256(&out_cues_bytes);
    crate::report_export::atomic_write_bytes(out_cues, &out_cues_bytes)?;

    // Reload strictly from serialized cue bytes before synthesis (zero original PCM).
    let reloaded: crate::reperform::Performance = serde_json::from_slice(&out_cues_bytes)?;
    reloaded.validate_source_free_packet()?;
    let dry_sha256 = if let Some(src_idx) = source_index {
        let sources = crate::studio_catalog::load_source_catalog_from_disk_or_embedded();
        let source = crate::studio_catalog::get_validated_source(&sources, src_idx)?;
        let voicing: crate::reperform::VoicingControls = match voicing_json {
            Some(p) => {
                let v_bytes = read_bounded_json_bytes(p, MAX_QA_JSON_BYTES, "Voicing file")?;
                let parsed: crate::reperform::VoicingControls = serde_json::from_slice(&v_bytes)?;
                validate_voicing_controls_finite(&parsed)?;
                parsed
            }
            None => crate::reperform::VoicingControls::default(),
        };
        let samples = reloaded.synthesize_dry_for_source_with_voicing(source, &voicing)?;
        crate::pipeline::write_wav_f32_atomic_with_hash(out_dry_wav, reloaded.rate(), &samples)?
            .sha256
    } else {
        reloaded.write_dry_wav(out_dry_wav)?;
        crate::digest::sha256(&std::fs::read(out_dry_wav)?)
    };
    let duration_s = reloaded.samples() as f64 / f64::from(reloaded.rate().max(1));
    Ok(serde_json::json!({
        "dry_sha256": dry_sha256,
        "cues_sha256": cues_sha256,
        "sample_rate": reloaded.rate(),
        "samples": reloaded.samples(),
        "duration_s": duration_s,
        "notes": reloaded.summarize_notes(),
        "transition_evidence": reloaded.transition_evidence(),
        "original_audio_opened": false,
    }))
}

#[path = "qa_verify_source.rs"]
mod verify_source;
pub use verify_source::verify_for_source;

#[path = "qa_guitar_harness.rs"]
mod guitar_harness;
pub use guitar_harness::{export_guitar_variants, guitar_boundaries, guitar_legacy};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reexported_qa_kernels_match_vx_qa() {
        let (x, m) = six_note();
        assert_eq!(x.len(), 192_000);
        assert_eq!(m["notes"].as_array().unwrap().len(), 6);
        let ok = vec![0.1_f32; 512];
        assert!(continuation_score(&ok, &ok, 44_100).is_ok());
    }

    #[test]
    fn bounded_json_reader_rejects_directories_and_oversized_files() {
        let dir = std::env::temp_dir().join(format!("vx_qa_bounded_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_bounded_json_bytes(&dir, 64, "Directory check").is_err());

        let big = dir.join("oversized.json");
        std::fs::write(&big, vec![b'a'; 128]).unwrap();
        assert!(read_bounded_json_bytes(&big, 64, "Oversized check").is_err());

        let small = dir.join("small.json");
        std::fs::write(&small, b"{}").unwrap();
        assert_eq!(
            read_bounded_json_bytes(&small, 64, "Small check").unwrap(),
            b"{}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_or_reuse_source_performance_rejects_mismatched_rate_and_reuses_non_guitar_capabilities(
    ) {
        let dir = std::env::temp_dir().join(format!("vx_qa_reuse_cues_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let wav_44k = dir.join("stale_44k.wav");
        let wav_48k = dir.join("take_48k.wav");
        let tone_44k: Vec<f32> = (0..11_025)
            .map(|i| 0.25 * (std::f32::consts::TAU * 523.25 * i as f32 / 44_100.0).sin())
            .collect();
        let tone_48k: Vec<f32> = (0..24_000)
            .map(|i| 0.25 * (std::f32::consts::TAU * 523.25 * i as f32 / 48_000.0).sin())
            .collect();
        crate::write_wav(44_100, &tone_44k, &wav_44k).unwrap();
        crate::write_wav(48_000, &tone_48k, &wav_48k).unwrap();

        let sources = crate::studio_catalog::source_catalog();
        let guitar_idx = sources
            .iter()
            .position(|s| {
                crate::reperform::source_analysis_capability(s)
                    == crate::reperform::SourceAnalysisCapability::GuitarPitched
            })
            .unwrap();
        let flute_idx = sources
            .iter()
            .position(|s| {
                crate::reperform::source_analysis_capability(s)
                    == crate::reperform::SourceAnalysisCapability::WoodwindFlutePitched
            })
            .unwrap();

        let stale_cues = dir.join("stale_44k.json");
        let fresh_cues = dir.join("fresh_48k.json");
        let first =
            prepare_or_reuse_source_performance(&wav_44k, guitar_idx, &stale_cues, None, false)
                .unwrap();
        assert!(!first.reused_existing);

        let mismatch = prepare_or_reuse_source_performance(
            &wav_48k,
            guitar_idx,
            &fresh_cues,
            Some(&stale_cues),
            false,
        )
        .unwrap();
        assert!(!mismatch.reused_existing);
        assert_eq!(mismatch.performance.rate(), 48_000);
        assert_eq!(mismatch.performance.samples(), 24_000);

        let flute_cues = dir.join("flute_48k.json");
        let flute_out2 = dir.join("flute_48k_reused.json");
        let flute_first =
            prepare_or_reuse_source_performance(&wav_48k, flute_idx, &flute_cues, None, false)
                .unwrap();
        assert!(!flute_first.reused_existing);
        let flute_second = prepare_or_reuse_source_performance(
            &wav_48k,
            flute_idx,
            &flute_out2,
            Some(&flute_cues),
            false,
        )
        .unwrap();
        assert!(flute_second.reused_existing);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
