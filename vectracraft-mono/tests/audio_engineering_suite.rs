// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;
use vectracraft_mono::{
    acoustics_physics,
    pipeline::{self, PluginId, PluginSlotConfig, PostDryPipelineConfig},
    research_diagnostics,
    string_state::{BodyResonanceConfig, BodyResonator},
    studio_catalog::{
        mic_catalog, source_catalog, surface_catalog, StudioRig, DIRECT_REF_DISTANCE_M,
        FEET_TO_METRES,
    },
    translation_layer,
};

const RATE: u32 = 48_000;

fn xorshift64(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    ((*state >> 11) as f64 / ((1_u64 << 53) as f64)) * 2.0 - 1.0
}

fn rms_db(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return -120.0;
    }
    let mean_sq = samples
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / samples.len() as f64;
    if mean_sq <= 1e-24 {
        -120.0
    } else {
        10.0 * mean_sq.log10()
    }
}

fn dc_offset(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.iter().map(|&s| f64::from(s)).sum::<f64>() / samples.len() as f64
}

fn peak_abs(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |m, &v| m.max(v.abs()))
}

fn normalize_rms_dbfs(samples: &mut [f32], target_dbfs: f64) {
    let cur = rms_db(samples);
    let gain = 10.0_f64.powf((target_dbfs - cur) / 20.0) as f32;
    for s in samples.iter_mut() {
        *s *= gain;
    }
}

/// Measure maximum narrowband spectral prominence (in dB above local neighborhood median)
/// to detect tonal whistles or narrowband ringing artifacts.
fn max_narrowband_prominence_db(
    samples: &[f32],
    rate: u32,
    min_hz: f64,
    max_hz: f64,
) -> (f64, f64) {
    let nfft = 8192_usize;
    let hop = nfft / 2;
    let n_bins = nfft / 2 + 1;
    let fs = f64::from(rate);
    let df = fs / nfft as f64;
    let win: Vec<f64> = (0..nfft)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / nfft as f64).cos()))
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut avg_psd = vec![0.0_f64; n_bins];
    let mut buf = vec![Complex::new(0.0_f64, 0.0_f64); nfft];
    let mut frames = 0usize;
    let mut pos = 0usize;
    while pos + nfft <= samples.len() {
        for i in 0..nfft {
            buf[i] = Complex::new(f64::from(samples[pos + i]) * win[i], 0.0);
        }
        fft.process(&mut buf);
        for k in 0..n_bins {
            avg_psd[k] += buf[k].norm_sqr();
        }
        frames += 1;
        pos += hop;
    }
    if frames == 0 {
        return (0.0, 0.0);
    }
    for v in &mut avg_psd {
        *v /= frames as f64;
    }
    let k_lo = ((min_hz / df).ceil() as usize).max(16);
    let k_hi = ((max_hz / df).floor() as usize).min(n_bins.saturating_sub(17));
    let mut worst_db = 0.0_f64;
    let mut worst_hz = 0.0_f64;
    let mut scratch = Vec::with_capacity(32);
    for k in k_lo..=k_hi {
        scratch.clear();
        scratch.extend_from_slice(&avg_psd[(k - 16)..(k - 4)]);
        scratch.extend_from_slice(&avg_psd[(k + 5)..=(k + 16)]);
        scratch.sort_by(f64::total_cmp);
        let med = scratch[scratch.len() / 2].max(1e-24);
        let prom_db = 10.0 * (avg_psd[k] / med).max(1e-12).log10();
        if prom_db > worst_db {
            worst_db = prom_db;
            worst_hz = k as f64 * df;
        }
    }
    (worst_db, worst_hz)
}

fn check_parseval_slices(samples: &[f32], label: &str) {
    let n = 4096_usize.min(samples.len());
    let mid = samples.len() / 2;
    let start = mid.saturating_sub(n / 2);
    let frame = &samples[start..start + n];
    let (full, one_sided) = research_diagnostics::check_rustfft_real_frame_f32(frame)
        .unwrap_or_else(|e| panic!("Parseval check errored for {label}: {e}"));
    assert!(
        full.passes && one_sided.passes,
        "Parseval failed for {label}: full={full:?}, one_sided={one_sided:?}"
    );
}

fn full_post_dry_cfg() -> PostDryPipelineConfig {
    PostDryPipelineConfig {
        mic_enabled: true,
        room_enabled: true,
        rig: StudioRig::sm7b_foam_reference(),
        plugin_slot: PluginSlotConfig {
            enabled: true,
            plugin_id: PluginId::PhaseLimiter,
            eq_low_db: 0.0,
            eq_high_db: 0.0,
            amount: 0.0, // unity drive, limiter active at -1.0 dBFS ceiling
            ceiling_dbfs: -1.0,
        },
        ..Default::default()
    }
}

#[test]
fn test_01_white_noise_full_band() {
    let n = RATE as usize * 5;
    let mut rng = 0x1234_5678_9abc_def1_u64;
    let mut noise: Vec<f32> = (0..n).map(|_| xorshift64(&mut rng) as f32).collect();
    // Remove tiny sample-mean DC from finite PRNG realization and calibrate to -12 dBFS.
    let raw_dc = dc_offset(&noise) as f32;
    for s in &mut noise {
        *s -= raw_dc;
    }
    normalize_rms_dbfs(&mut noise, -12.0);
    let in_rms = rms_db(&noise);
    println!(
        "[Test 1] Input white noise: rms={in_rms:.3} dBFS, dc={:.6}, peak={:.4}",
        dc_offset(&noise),
        peak_abs(&noise)
    );

    // A) End-to-end Bedroom Translator -> Stage 1 cue extraction & synth
    let translated = translation_layer::analyze_from_bedroom_recording(&noise, RATE)
        .expect("bedroom translation on white noise");
    let (conditioned, profile) = translation_layer::condition_bedroom_for_analysis(&noise, RATE);
    println!(
        "[Test 1] Translator profile: hum={:?}, raw_rms={:.2} dBFS, cond_rms={:.2} dBFS, notes={}",
        profile.mains_hum_hz,
        profile.raw_rms_dbfs,
        rms_db(&conditioned),
        translated.performance.notes().len()
    );
    assert!(
        profile.mains_hum_hz.is_none(),
        "White noise should not false-trigger mains hum detection: {:?}",
        profile.mains_hum_hz
    );
    let stage1_dry = translated
        .performance
        .synthesize_dry_with_body_resonance(&BodyResonanceConfig::default())
        .expect("stage 1 dry synth");
    check_parseval_slices(&stage1_dry, "test1_stage1_dry");

    // B) DSP signal chain: Stage 1 BodyResonator -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Limiter
    let mut body_buf: Vec<f64> = noise.iter().map(|&s| f64::from(s)).collect();
    let mut body = BodyResonator::new(f64::from(RATE), BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();

    // Check individual stage gains + full chain
    let mut s3_cfg = cfg.clone();
    s3_cfg.room_enabled = false;
    s3_cfg.plugin_slot.enabled = false;
    let out_s3 =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &s3_cfg, &sources, &mics, &surfaces);

    let mut s4_cfg = cfg.clone();
    s4_cfg.mic_enabled = false;
    s4_cfg.plugin_slot.enabled = false;
    let out_s4 =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &s4_cfg, &sources, &mics, &surfaces);

    let out_full =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);

    let body_rms = rms_db(&body_f32);
    let s3_rms = rms_db(&out_s3.samples);
    let s4_rms = rms_db(&out_s4.samples);
    let full_rms = rms_db(&out_full.samples);
    let full_dc = dc_offset(&out_full.samples);
    let full_peak = peak_abs(&out_full.samples);
    let (body_prom_db, body_prom_hz) =
        max_narrowband_prominence_db(&body_f32, RATE, 60.0, 18_000.0);
    let (full_prom_db, full_prom_hz) =
        max_narrowband_prominence_db(&out_full.samples, RATE, 60.0, 18_000.0);
    let loudness = acoustics_physics::measure_loudness_bs1770(&[&out_full.samples], RATE);

    println!(
        "[Test 1] RMS chain: in={in_rms:.2} -> body={body_rms:.2} ({:+.2} dB) -> s3_only={s3_rms:.2} -> s4_only={s4_rms:.2} -> full={full_rms:.2} ({:+.2} dB)",
        body_rms - in_rms,
        full_rms - in_rms
    );
    println!(
        "[Test 1] Full output: dc={full_dc:.6}, peak={full_peak:.4}, tp={:.2} dBTP, lufs={:.2}, body_prom={body_prom_db:.2} dB @ {body_prom_hz:.1} Hz, full_prom={full_prom_db:.2} dB @ {full_prom_hz:.1} Hz",
        loudness.true_peak_dbtp, loudness.integrated_lufs
    );

    // Checks
    check_parseval_slices(&noise, "test1_input");
    check_parseval_slices(&conditioned, "test1_conditioned");
    check_parseval_slices(&body_f32, "test1_body");
    check_parseval_slices(&out_full.samples, "test1_full");

    assert!(full_dc.abs() < 1e-3, "Excessive DC offset: {full_dc}");
    assert!(full_peak < 1.0, "Output clipped: peak={full_peak}");
    assert!(
        full_prom_db < 6.0,
        "Narrowband tonal artifact in output: {full_prom_db:.2} dB @ {full_prom_hz:.1} Hz"
    );
    // Body broadband passband matches 20*log10(dry_mix = 0.70) = -3.10 dB within 0.5 dB.
    let expected_body_db = 20.0 * BodyResonanceConfig::default().dry_mix.log10();
    assert!(
        ((body_rms - in_rms) - expected_body_db).abs() <= 0.5,
        "Body broadband gain drifted from dry_mix: got {:+.2} dB, expected {expected_body_db:+.2} dB",
        body_rms - in_rms
    );
    // Stage 4 foam reference room under canonical Timing::Physical (H15) obeys physical 1/r
    // direct-path attenuation (20*log10(DIRECT_REF_DISTANCE_M / d)) at 2.0 ft within 0.5 dB
    // across the active signal window (with sinc16 direct-path fractional delay eliminating HF droop).
    let dist_m = 2.0 * f64::from(FEET_TO_METRES);
    let expected_s4_phys_db = 20.0 * (DIRECT_REF_DISTANCE_M / dist_m).log10();
    let s4_active_rms = rms_db(&out_s4.samples[..body_f32.len().min(out_s4.samples.len())]);
    assert!(
        ((s4_active_rms - body_rms) - expected_s4_phys_db).abs() <= 0.5,
        "Room stage physical 1/r energy drifted > 0.5 dB: got {:+.2} dB, expected {expected_s4_phys_db:+.2} dB (full-buffer {:+.2} dB)",
        s4_active_rms - body_rms,
        s4_rms - body_rms
    );
    // Fixed-block audition mode (Timing::AlignDirect) preserves broadband unity energy within 0.5 dB.
    let out_s4_aligned = pipeline::run_post_dry_pipeline_fixed_block(
        &body_f32, RATE, &s4_cfg, &sources, &mics, &surfaces,
    );
    let s4_aligned_rms = rms_db(&out_s4_aligned.samples);
    assert!(
        (s4_aligned_rms - body_rms).abs() <= 0.5,
        "Aligned-direct room stage energy drift exceeded 0.5 dB: {:+.2} dB",
        s4_aligned_rms - body_rms
    );
}

fn band_rms_db(samples: &[f32], rate: u32, f_lo: f64, f_hi: f64) -> f64 {
    let nfft = 16384_usize
        .min(samples.len().next_power_of_two() / 2)
        .max(2048);
    let hop = nfft / 2;
    let fs = f64::from(rate);
    let df = fs / nfft as f64;
    let win: Vec<f64> = (0..nfft)
        .map(|i| 0.5 * (1.0 - (TAU * i as f64 / nfft as f64).cos()))
        .collect();
    let win_pow: f64 = win.iter().map(|w| w * w).sum();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut buf = vec![Complex::new(0.0_f64, 0.0_f64); nfft];
    let k_lo = ((f_lo / df).floor() as usize).max(1);
    let k_hi = ((f_hi / df).ceil() as usize).min(nfft / 2 - 1);
    let mut acc = 0.0_f64;
    let mut frames = 0usize;
    let mut pos = 0usize;
    while pos + nfft <= samples.len() {
        for i in 0..nfft {
            buf[i] = Complex::new(f64::from(samples[pos + i]) * win[i], 0.0);
        }
        fft.process(&mut buf);
        let mut band_e = 0.0_f64;
        for bin in &buf[k_lo..=k_hi] {
            band_e += 2.0 * bin.norm_sqr() / (nfft as f64 * win_pow);
        }
        acc += band_e;
        frames += 1;
        pos += hop;
    }
    if frames == 0 || acc <= 1e-24 {
        -120.0
    } else {
        10.0 * (acc / frames as f64).log10()
    }
}

#[test]
fn test_02_brown_noise_1_over_f2() {
    let n = RATE as usize * 5;
    let mut rng = 0x9e37_79b9_7f4a_7c15_u64;
    // Leaky integrator (fc ~ 12 Hz) produces genuine 1/f^2 brown noise across 20 Hz..20 kHz
    // without unbounded random-walk DC in the test generator itself.
    let leak = (-TAU * 12.0 / f64::from(RATE)).exp();
    let mut y = 0.0_f64;
    let mut brown = Vec::with_capacity(n);
    for _ in 0..n {
        y = leak * y + xorshift64(&mut rng);
        brown.push(y as f32);
    }
    let raw_dc = dc_offset(&brown) as f32;
    for s in &mut brown {
        *s -= raw_dc;
    }
    normalize_rms_dbfs(&mut brown, -12.0);
    let in_rms = rms_db(&brown);
    let in_lf = band_rms_db(&brown, RATE, 25.0, 250.0);
    println!(
        "[Test 2] Input brown noise: rms={in_rms:.3} dBFS, lf(25-250Hz)={in_lf:.2} dBFS, dc={:.6}, peak={:.4}",
        dc_offset(&brown),
        peak_abs(&brown)
    );

    // A) Bedroom Translator -> Stage 1
    let (conditioned, profile) = translation_layer::condition_bedroom_for_analysis(&brown, RATE);
    let translated = translation_layer::analyze_from_bedroom_recording(&brown, RATE)
        .expect("bedroom translation on brown noise");
    println!(
        "[Test 2] Translator: hum={:?}, cond_rms={:.2} dBFS, notes={}",
        profile.mains_hum_hz,
        rms_db(&conditioned),
        translated.performance.notes().len()
    );
    check_parseval_slices(&conditioned, "test2_conditioned");

    // B) Stage 1 Body -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Limiter
    let mut body_buf: Vec<f64> = brown.iter().map(|&s| f64::from(s)).collect();
    let mut body = BodyResonator::new(f64::from(RATE), BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();
    let out_full =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);

    let body_lf = band_rms_db(&body_f32, RATE, 25.0, 250.0);
    let full_lf = band_rms_db(&out_full.samples, RATE, 25.0, 250.0);
    let full_rms = rms_db(&out_full.samples);
    let full_dc = dc_offset(&out_full.samples);
    let full_peak = peak_abs(&out_full.samples);

    println!(
        "[Test 2] Chain: in_lf={in_lf:.2} -> body_lf={body_lf:.2} ({:+.2} dB) -> full_lf={full_lf:.2} ({:+.2} dB), full_rms={full_rms:.2}, dc={full_dc:.6}, peak={full_peak:.4}",
        body_lf - in_lf,
        full_lf - in_lf
    );

    check_parseval_slices(&brown, "test2_input");
    check_parseval_slices(&body_f32, "test2_body");
    check_parseval_slices(&out_full.samples, "test2_full");

    assert!(
        full_dc.abs() < 2e-3,
        "Runaway DC offset on brown noise: {full_dc}"
    );
    assert!(full_peak < 1.0, "Brown noise clipped: peak={full_peak}");
    assert!(
        (body_lf - in_lf) > -6.0 && (body_lf - in_lf) < 4.5,
        "Body filter collapsed or exaggerated LF energy: {:+.2} dB",
        body_lf - in_lf
    );
    assert!(
        (full_lf - in_lf) > -8.0 && (full_lf - in_lf) < 4.5,
        "Full pipeline collapsed or exaggerated LF energy: {:+.2} dB",
        full_lf - in_lf
    );
}

fn generate_log_sweep(
    rate: u32,
    duration_s: f64,
    f0: f64,
    f1: f64,
    amp: f64,
    fade_s: f64,
) -> Vec<f32> {
    let n = (f64::from(rate) * duration_s).round() as usize;
    let fs = f64::from(rate);
    let k = (f1 / f0).ln();
    let fade_n = (fade_s * fs).round() as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / fs;
        let phase = TAU * f0 * duration_s / k * ((t * k / duration_s).exp() - 1.0);
        let mut w = 1.0_f64;
        if i < fade_n {
            w = 0.5 * (1.0 - (std::f64::consts::PI * i as f64 / fade_n as f64).cos());
        } else if i + fade_n >= n {
            let rem = n - 1 - i;
            w = 0.5 * (1.0 - (std::f64::consts::PI * rem as f64 / fade_n as f64).cos());
        }
        out.push((amp * w * phase.sin()) as f32);
    }
    out
}

#[test]
fn test_03_sine_sweep_20hz_to_20khz() {
    let dur_s = 10.0_f64;
    let f0 = 20.0_f64;
    let f1 = 20_000.0_f64;
    let sweep = generate_log_sweep(RATE, dur_s, f0, f1, 0.25, 0.015);
    let fs = f64::from(RATE);
    let ln_ratio = (f1 / f0).ln();

    // Bedroom Translator conditioning check
    let (cond, prof) = translation_layer::condition_bedroom_for_analysis(&sweep, RATE);
    println!(
        "[Test 3] Translator: hum={:?}, cond_rms={:.2} dBFS, cond_peak={:.4}",
        prof.mains_hum_hz,
        rms_db(&cond),
        peak_abs(&cond)
    );
    assert!(
        prof.mains_hum_hz.is_none(),
        "Sweep should not trigger stationary mains hum detector: {:?}",
        prof.mains_hum_hz
    );

    // Stage 1 Body -> Stage 3 Mic -> Stage 4 Room -> Stage 5 Limiter
    let mut body_buf: Vec<f64> = sweep.iter().map(|&s| f64::from(s)).collect();
    let mut body = BodyResonator::new(fs, BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();
    let mut room_only_cfg = cfg.clone();
    room_only_cfg.mic_enabled = false;
    room_only_cfg.plugin_slot.enabled = false;
    let mut mic_only_cfg = cfg.clone();
    mic_only_cfg.room_enabled = false;
    mic_only_cfg.plugin_slot.enabled = false;
    let out_mic =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &mic_only_cfg, &sources, &mics, &surfaces);
    let out_room = pipeline::run_post_dry_pipeline(
        &body_f32,
        RATE,
        &room_only_cfg,
        &sources,
        &mics,
        &surfaces,
    );
    let out_full =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);

    // Measure body resonance peaks at 100 Hz, 200 Hz vs 1000 Hz using instantaneous sweep time
    let time_of_freq = |f: f64| -> usize {
        let t = dur_s * (f / f0).ln() / ln_ratio;
        (t * fs).round() as usize
    };
    let local_rms_at = |sig: &[f32], f: f64| -> f64 {
        let c = time_of_freq(f);
        let half = (0.040 * fs) as usize;
        rms_db(&sig[c.saturating_sub(half)..(c + half).min(sig.len())])
    };
    let body_100 = local_rms_at(&body_f32, 100.0);
    let body_200 = local_rms_at(&body_f32, 200.0);
    let body_1000 = local_rms_at(&body_f32, 1000.0);
    let peak_100_db = body_100 - body_1000;
    let peak_200_db = body_200 - body_1000;

    // Frame-by-frame continuity check across 35 Hz .. 12 kHz (20 ms frames, 10 ms hop)
    let win = (0.020 * fs) as usize;
    let hop = (0.010 * fs) as usize;
    let start_i = time_of_freq(35.0);
    let end_i = time_of_freq(12_000.0);
    let scan_sweep = |sig: &[f32]| -> (f64, f64, f64, f64) {
        let mut prev_db: Option<f64> = None;
        let mut min_db = f64::INFINITY;
        let mut min_hz = 0.0_f64;
        let mut max_jump_db = 0.0_f64;
        let mut max_jump_hz = 0.0_f64;
        let mut pos = start_i;
        while pos + win <= end_i {
            let cur = rms_db(&sig[pos..pos + win]);
            let t = (pos as f64) / fs;
            let hz = f0 * (t * ln_ratio / dur_s).exp();
            if cur < min_db {
                min_db = cur;
                min_hz = hz;
            }
            if let Some(p) = prev_db {
                let jump = (cur - p).abs();
                if jump > max_jump_db {
                    max_jump_db = jump;
                    max_jump_hz = hz;
                }
            }
            prev_db = Some(cur);
            pos += hop;
        }
        (min_db, min_hz, max_jump_db, max_jump_hz)
    };
    let plan_sm7 = vectracraft_mono::studio_catalog::capture_paths_6band(
        &cfg.rig,
        &sources,
        &mics,
        &surfaces,
        4,
        vectracraft_mono::studio_catalog::Timing::AlignDirect,
    );
    let early_only =
        vectracraft_mono::studio_catalog::render_capture_6band(&body_f32, RATE, &plan_sm7);
    let (early_min, early_min_hz, early_jump, early_jump_hz) = scan_sweep(&early_only);
    // Compute exact physical low-band transfer function H_phys(f) = sum g_0 * exp(-j*2*pi*f*delay)
    // with ZERO crossover phase lag, to see if the 105.7 Hz dip is physical cubic-room SBIR or Lr4 phase lag.
    let mut phys_min_db = f64::INFINITY;
    let mut phys_min_hz = 0.0_f64;
    for fi in 35..=200 {
        let f = fi as f64;
        let (mut re, mut im) = (0.0_f64, 0.0_f64);
        for p in &plan_sm7.paths {
            let ph = -TAU * f * p.delay_s;
            re += p.band_gains[0] * ph.cos();
            im += p.band_gains[0] * ph.sin();
        }
        let mag_db = 20.0 * (re * re + im * im).sqrt().max(1e-9).log10();
        if mag_db < phys_min_db {
            phys_min_db = mag_db;
            phys_min_hz = f;
        }
    }
    println!("[Test 3] Pure physical plan_sm7 low-band H(f) min = {phys_min_db:+.2} dB @ {phys_min_hz:.1} Hz (paths={})", plan_sm7.paths.len());
    let mut med_cfg = cfg.clone();
    med_cfg.rig.room_preset = vectracraft_mono::studio_catalog::RoomPreset::Medium;
    med_cfg.rig.dimensions_m = vectracraft_mono::studio_catalog::RoomPreset::Medium.dimensions_m();
    med_cfg.rig.surface_faces =
        vectracraft_mono::studio_catalog::RoomPreset::Medium.default_surface_faces();
    let out_med =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &med_cfg, &sources, &mics, &surfaces);
    let (med_min, med_min_hz, med_jump, med_jump_hz) = scan_sweep(&out_med.samples);

    let mut mic_room_cfg = cfg.clone();
    mic_room_cfg.plugin_slot.enabled = false;
    let out_mic_room =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &mic_room_cfg, &sources, &mics, &surfaces);
    let (mr_min, mr_min_hz, mr_jump, mr_jump_hz) = scan_sweep(&out_mic_room.samples);
    let (body_min, body_min_hz, body_jump, body_jump_hz) = scan_sweep(&body_f32);
    let (mic_min, mic_min_hz, mic_jump, mic_jump_hz) = scan_sweep(&out_mic.samples);
    let (room_min, room_min_hz, room_jump, room_jump_hz) = scan_sweep(&out_room.samples);
    let (min_db, min_hz, max_jump_db, max_jump_hz) = scan_sweep(&out_full.samples);
    println!(
        "[Test 3] Per-stage scan (35Hz-12kHz):\n  body : min={body_min:.2} dBFS @ {body_min_hz:.1} Hz, max_step={body_jump:.2} dB @ {body_jump_hz:.1} Hz\n  mic  : min={mic_min:.2} dBFS @ {mic_min_hz:.1} Hz, max_step={mic_jump:.2} dB @ {mic_jump_hz:.1} Hz\n  room : min={room_min:.2} dBFS @ {room_min_hz:.1} Hz, max_step={room_jump:.2} dB @ {room_jump_hz:.1} Hz\n  early: min={early_min:.2} dBFS @ {early_min_hz:.1} Hz, max_step={early_jump:.2} dB @ {early_jump_hz:.1} Hz\n  m+rm : min={mr_min:.2} dBFS @ {mr_min_hz:.1} Hz, max_step={mr_jump:.2} dB @ {mr_jump_hz:.1} Hz\n  med  : min={med_min:.2} dBFS @ {med_min_hz:.1} Hz, max_step={med_jump:.2} dB @ {med_jump_hz:.1} Hz\n  full : min={min_db:.2} dBFS @ {min_hz:.1} Hz, max_step={max_jump_db:.2} dB @ {max_jump_hz:.1} Hz"
    );

    // Start & end click check: first 5 ms (during cosine fade-in) and last 2 ms (end of cosine fade-out)
    let start_click = out_full.samples[..(0.005 * fs) as usize]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    let end_click = out_full.samples[out_full.samples.len() - (0.002 * fs) as usize..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    let last_sample = out_full.samples.last().copied().unwrap_or(0.0).abs();

    // Check room does not ring at a single narrowband frequency
    let (room_prom_db, room_prom_hz) =
        max_narrowband_prominence_db(&out_room.samples, RATE, 80.0, 14_000.0);

    println!(
        "[Test 3] Body peaks: 100Hz={peak_100_db:+.2} dB, 200Hz={peak_200_db:+.2} dB (ref 1kHz={body_1000:.2} dBFS)"
    );
    println!(
        "[Test 3] Sweep edges/room: start_click={start_click:.5}, end_click={end_click:.5}, last_sample={last_sample:.5}, room_prom={room_prom_db:.2} dB @ {room_prom_hz:.1} Hz"
    );

    check_parseval_slices(&out_full.samples, "test3_sweep_full");
    check_parseval_slices(&out_med.samples, "test3_sweep_medium");
    // Under canonical Timing::Physical (H15), Stage 4 room outputs at 2.0 ft carry exact
    // 1/r direct-path attenuation relative to DIRECT_REF_DISTANCE_M (0.40 m -> -3.66 dB at 2.0 ft).
    let dist_atten_db = 20.0 * (DIRECT_REF_DISTANCE_M / (2.0 * f64::from(FEET_TO_METRES))).log10();
    let out_room_aligned = pipeline::run_post_dry_pipeline_fixed_block(
        &body_f32,
        RATE,
        &room_only_cfg,
        &sources,
        &mics,
        &surfaces,
    );
    let (room_aligned_min, _, room_aligned_jump, _) = scan_sweep(&out_room_aligned.samples);

    assert!(
        body_min > -24.0 && body_jump < 2.5,
        "Body sweep discontinuity: min={body_min:.2}, step={body_jump:.2}"
    );
    assert!(
        mic_min > -24.0 && mic_jump < 2.5,
        "Mic sweep discontinuity: min={mic_min:.2}, step={mic_jump:.2}"
    );
    assert!(
        room_min > -28.0 + dist_atten_db && room_jump < 3.5,
        "Omni room sweep discontinuity (Timing::Physical): min={room_min:.2} (floor {:.2}), step={room_jump:.2}",
        -28.0 + dist_atten_db
    );
    assert!(
        room_aligned_min > -28.0 && room_aligned_jump < 3.5,
        "Omni room sweep discontinuity (Timing::AlignDirect): min={room_aligned_min:.2}, step={room_aligned_jump:.2}"
    );
    assert!(
        med_min > -31.0 + dist_atten_db && med_jump < 4.5,
        "Medium room full-chain sweep dropout/jump: min={med_min:.2} dBFS @ {med_min_hz:.1} Hz (floor {:.2}), step={med_jump:.2} dB @ {med_jump_hz:.1} Hz",
        -31.0 + dist_atten_db
    );
    // 10x10x10 cubic foam room has a physical ~-24 dB low-frequency SBIR comb null (pure physics = -23.9 dB @ 131 Hz,
    // shifted to 105.7 Hz by LR4 reflection phase); verify it stays finite with no digital dropout.
    assert!(
        min_db > -45.0,
        "Digital dropout in cubic foam room sweep: min_rms={min_db:.2} dBFS @ {min_hz:.1} Hz"
    );
    assert!(start_click < 0.02, "Start click detected: {start_click}");
    assert!(end_click < 0.02, "End click detected: {end_click}");
    assert!(
        (0.5..=4.0).contains(&peak_100_db),
        "100 Hz body peak should be gentle (0.5..4.0 dB): {peak_100_db:+.2} dB"
    );
    assert!(
        (0.3..=3.5).contains(&peak_200_db),
        "200 Hz body peak should be gentle (0.3..3.5 dB): {peak_200_db:+.2} dB"
    );
    assert!(
        room_prom_db < 10.0,
        "Room rang at a single narrowband frequency: {room_prom_db:.2} dB @ {room_prom_hz:.1} Hz"
    );
}

fn fft_convolve_f64(a: &[f64], b: &[f64]) -> Vec<f64> {
    let out_len = a.len() + b.len() - 1;
    let nfft = out_len.next_power_of_two();
    let mut planner = FftPlanner::<f64>::new();
    let fwd = planner.plan_fft_forward(nfft);
    let inv = planner.plan_fft_inverse(nfft);
    let mut fa = vec![Complex::new(0.0_f64, 0.0_f64); nfft];
    let mut fb = vec![Complex::new(0.0_f64, 0.0_f64); nfft];
    for (i, &v) in a.iter().enumerate() {
        fa[i].re = v;
    }
    for (i, &v) in b.iter().enumerate() {
        fb[i].re = v;
    }
    fwd.process(&mut fa);
    fwd.process(&mut fb);
    for i in 0..nfft {
        fa[i] *= fb[i];
    }
    inv.process(&mut fa);
    let scale = 1.0 / nfft as f64;
    fa[..out_len].iter().map(|c| c.re * scale).collect()
}

#[test]
fn test_04_inverse_sweep_impulse_response() {
    let dur_s = 6.0_f64;
    let pad_s = 2.0_f64;
    let f0 = 20.0_f64;
    let f1 = 20_000.0_f64;
    let fs = f64::from(RATE);
    let ln_ratio = (f1 / f0).ln();

    let sweep = generate_log_sweep(RATE, dur_s, f0, f1, 0.20, 0.015);
    let n_sweep = sweep.len();
    let n_pad = (pad_s * fs).round() as usize;
    let mut padded = Vec::with_capacity(n_sweep + n_pad);
    padded.extend_from_slice(&sweep);
    padded.resize(n_sweep + n_pad, 0.0_f32);

    // Matched Farina inverse filter: time-reversed sweep weighted by exp(-i * ln(f1/f0) / (N-1))
    let inv_filter: Vec<f64> = (0..n_sweep)
        .map(|i| {
            let weight = (-(i as f64 / (n_sweep - 1) as f64) * ln_ratio).exp();
            f64::from(sweep[n_sweep - 1 - i]) * weight
        })
        .collect();

    // 1) Self-check deconvolution identity on raw sweep
    let raw_f64: Vec<f64> = sweep.iter().map(|&s| f64::from(s)).collect();
    let ir_id = fft_convolve_f64(&raw_f64, &inv_filter);
    let (id_peak_idx, id_peak_val) =
        ir_id
            .iter()
            .enumerate()
            .fold((0usize, 0.0_f64), |(bi, bv), (i, &v)| {
                if v.abs() > bv {
                    (i, v.abs())
                } else {
                    (bi, bv)
                }
            });
    assert!(id_peak_val > 1e-6, "Identity deconvolution peak vanished");
    assert!(
        id_peak_idx.abs_diff(n_sweep - 1) <= 2,
        "Identity IR peak misaligned: idx={id_peak_idx} vs expected {}",
        n_sweep - 1
    );
    let id_pre_max = ir_id
        [id_peak_idx - (0.500 * fs) as usize..id_peak_idx - (0.010 * fs) as usize]
        .iter()
        .fold(0.0_f64, |m, &v| m.max(v.abs()));
    let id_pre_db = 20.0 * (id_pre_max / id_peak_val).max(1e-12).log10();

    // 2) Full linear pipeline: Stage 1 Body -> Stage 3 SM7B -> Stage 4 Foam Room -> Stage 5 Limiter (below ceiling)
    let mut body_buf: Vec<f64> = padded.iter().map(|&s| f64::from(s)).collect();
    let mut body = BodyResonator::new(fs, BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();
    let out_full =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);

    let body_ir = fft_convolve_f64(&body_buf, &inv_filter);
    let full_f64: Vec<f64> = out_full.samples.iter().map(|&s| f64::from(s)).collect();
    let full_ir = fft_convolve_f64(&full_f64, &inv_filter);

    let analyze_ir = |ir: &[f64], label: &str| {
        let search_lo = (n_sweep - 1).saturating_sub((0.020 * fs) as usize);
        let search_hi = (n_sweep - 1 + (0.020 * fs) as usize).min(ir.len());
        let (rel_i, peak) = ir[search_lo..search_hi].iter().enumerate().fold(
            (0usize, 0.0_f64),
            |(bi, bv), (i, &v)| {
                if v.abs() > bv {
                    (i, v.abs())
                } else {
                    (bi, bv)
                }
            },
        );
        let p_idx = search_lo + rel_i;
        let offset_ms = (p_idx as isize - (n_sweep - 1) as isize) as f64 * 1000.0 / fs;

        let win_rms_rel_db = |start_ms: f64, end_ms: f64| -> f64 {
            let a = (p_idx as isize + (start_ms * 0.001 * fs).round() as isize).max(0) as usize;
            let b = ((p_idx as isize + (end_ms * 0.001 * fs).round() as isize).max(0) as usize)
                .min(ir.len());
            if b <= a {
                return -120.0;
            }
            let ms = ir[a..b].iter().map(|&v| v * v).sum::<f64>() / (b - a) as f64;
            10.0 * (ms / (peak * peak).max(1e-24)).max(1e-18).log10()
        };
        let pre_peak_db = 20.0
            * (ir[p_idx - (0.500 * fs) as usize..p_idx - (0.015 * fs) as usize]
                .iter()
                .fold(0.0_f64, |m, &v| m.max(v.abs()))
                / peak.max(1e-12))
            .max(1e-12)
            .log10();
        let tail_50_150 = win_rms_rel_db(50.0, 150.0);
        let tail_250_500 = win_rms_rel_db(250.0, 500.0);
        let tail_1000_1500 = win_rms_rel_db(1000.0, 1500.0);
        let norm_peak_db = 20.0 * (peak / id_peak_val).max(1e-12).log10();
        let tail_f32: Vec<f32> = ir
            [p_idx + (0.030 * fs) as usize..(p_idx + (1.030 * fs) as usize).min(ir.len())]
            .iter()
            .map(|&v| (v / peak.max(1e-12)) as f32)
            .collect();
        let (tail_prom_db, tail_prom_hz) =
            max_narrowband_prominence_db(&tail_f32, RATE, 60.0, 12_000.0);
        println!(
            "[Test 4] IR({label}): gain={norm_peak_db:+.2} dB, offset={offset_ms:+.2} ms, pre(-500..-15ms)={pre_peak_db:.1} dB, tail[50..150ms]={tail_50_150:.1} dB, tail[250..500ms]={tail_250_500:.1} dB, tail[1000..1500ms]={tail_1000_1500:.1} dB, tail_prom={tail_prom_db:.2} dB @ {tail_prom_hz:.1} Hz"
        );
        (
            offset_ms,
            pre_peak_db,
            tail_50_150,
            tail_250_500,
            tail_1000_1500,
            tail_prom_db,
        )
    };

    println!("[Test 4] Identity sweep deconvolution: peak_idx={id_peak_idx}, pre(-500..-10ms)={id_pre_db:.1} dB");
    let (body_off, body_pre, _b50, b250, b1000, _bprom) = analyze_ir(&body_ir, "body");
    let (full_off, full_pre, f50, f250, f1000, fprom) = analyze_ir(&full_ir, "full_pipeline");

    assert!(
        id_pre_db < -40.0,
        "Identity deconvolution sidelobes too high: {id_pre_db:.1} dB"
    );
    assert!(
        body_off.abs() < 3.0,
        "Body IR peak shifted excessively: {body_off:+.2} ms"
    );
    assert!(
        full_off.abs() < 5.0,
        "Full IR peak shifted excessively: {full_off:+.2} ms"
    );
    assert!(
        body_pre < -35.0,
        "Body IR pre-ringing too high: {body_pre:.1} dB"
    );
    assert!(
        full_pre < -35.0,
        "Full IR pre-ringing too high: {full_pre:.1} dB"
    );
    assert!(
        b250 < -50.0 && b1000 < -65.0,
        "Body IR failed to decay cleanly: 250ms={b250:.1}, 1000ms={b1000:.1}"
    );
    assert!(f50 < -25.0, "Full IR early tail too hot: {f50:.1} dB");
    assert!(
        f250 < f50,
        "Full IR tail not decaying monotonically: 50ms={f50:.1}, 250ms={f250:.1}"
    );
    assert!(
        f1000 < -55.0,
        "Full IR tail ringing too long at 1.0-1.5s: {f1000:.1} dB"
    );
    assert!(
        fprom < 14.0,
        "Full IR tail has excessive single-frequency whistle: {fprom:.2} dB"
    );
}
