// SPDX-License-Identifier: LicenseRef-VectraCraft-Source-Available-1.0

use rustfft::{num_complex::Complex, FftPlanner};
use std::f64::consts::TAU;
use vectracraft_mono::{
    acoustics_physics,
    pipeline::{self, PluginId, PluginSlotConfig, PostDryPipelineConfig},
    research_diagnostics,
    string_state::{BodyResonanceConfig, BodyResonator},
    studio_catalog::{mic_catalog, source_catalog, surface_catalog, StudioRig},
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

/// Measure fundamental power vs out-of-band / harmonic distortion (THD+N ratio in dB)
/// on a steady-state slice of a pure sine tone at `f_hz`.
fn tone_thd_and_spurious_db(samples: &[f32], rate: u32, f_hz: f64) -> (f64, f64) {
    let nfft = 16_384_usize;
    let mid = samples.len() / 2;
    let start = mid.saturating_sub(nfft / 2);
    let slice = &samples[start..start + nfft];
    let fs = f64::from(rate);
    let df = fs / nfft as f64;
    let win: Vec<f64> = (0..nfft)
        .map(|i| {
            // Blackman-Harris 4-term window for >90 dB sidelobe suppression
            let x = TAU * i as f64 / nfft as f64;
            0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos()
        })
        .collect();
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut buf: Vec<Complex<f64>> = slice
        .iter()
        .enumerate()
        .map(|(i, &s)| Complex::new(f64::from(s) * win[i], 0.0))
        .collect();
    fft.process(&mut buf);

    let k0 = (f_hz / df).round() as usize;
    let guard = 6usize;
    let mut fund_e = 0.0_f64;
    let mut non_fund_e = 0.0_f64;
    let mut worst_spur = 0.0_f64;
    for (k, bin) in buf.iter().enumerate().take(nfft / 2 + 1).skip(1) {
        let p = bin.norm_sqr();
        if k.abs_diff(k0) <= guard {
            fund_e += p;
        } else {
            non_fund_e += p;
            if p > worst_spur {
                worst_spur = p;
            }
        }
    }
    let thd_n_db = 10.0 * (non_fund_e / fund_e.max(1e-24)).max(1e-18).log10();
    let worst_spur_db = 10.0 * (worst_spur / fund_e.max(1e-24)).max(1e-18).log10();
    (thd_n_db, worst_spur_db)
}

#[test]
fn test_05_pure_tones_critical_frequencies() {
    let freqs = [
        50.0_f64, 60.0, 100.0, 200.0, 440.0, 1000.0, 5000.0, 10_000.0, 15_000.0,
    ];
    let dur_s = 2.0_f64;
    let fs = f64::from(RATE);
    let n = (dur_s * fs).round() as usize;
    let fade_n = (0.015 * fs).round() as usize;
    let amp = 10.0_f64.powf(-12.0 / 20.0) * std::f64::consts::SQRT_2; // -12 dBFS RMS sine

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();

    for &f_hz in &freqs {
        let tone: Vec<f32> = (0..n)
            .map(|i| {
                let mut w = 1.0_f64;
                if i < fade_n {
                    w = 0.5 * (1.0 - (std::f64::consts::PI * i as f64 / fade_n as f64).cos());
                } else if i + fade_n >= n {
                    let rem = n - 1 - i;
                    w = 0.5 * (1.0 - (std::f64::consts::PI * rem as f64 / fade_n as f64).cos());
                }
                (amp * w * (TAU * f_hz * i as f64 / fs).sin()) as f32
            })
            .collect();

        // 1) Bedroom Translator hum-removal & conditioning check
        let (cond, prof) = translation_layer::condition_bedroom_for_analysis(&tone, RATE);
        let in_mid_rms = rms_db(&tone[n / 4..3 * n / 4]);
        let cond_mid_rms = rms_db(&cond[n / 4..3 * n / 4]);
        let cond_loss_db = cond_mid_rms - in_mid_rms;

        // 2) Stage 1 BodyResonator linearity check
        let mut body_buf: Vec<f64> = tone.iter().map(|&s| f64::from(s)).collect();
        let mut body = BodyResonator::new(fs, BodyResonanceConfig::default());
        body.process_buffer(&mut body_buf);
        let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();
        let (body_thdn, body_spur) = tone_thd_and_spurious_db(&body_f32, RATE, f_hz);

        // 3) Full Stages 3-5 check (THD/aliasing)
        let out_full =
            pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);
        let (full_thdn, full_spur) = tone_thd_and_spurious_db(&out_full.samples, RATE, f_hz);

        println!(
            "[Test 5] {f_hz:7.1} Hz | Translator: hum={:?}, cond_delta={cond_loss_db:+.2} dB | Body: thd+n={body_thdn:.1} dB, spur={body_spur:.1} dB | Full: thd+n={full_thdn:.1} dB, spur={full_spur:.1} dB",
            prof.mains_hum_hz
        );

        assert!(
            cond_loss_db > -6.0,
            "Translator notched musical tone at {f_hz} Hz: delta={cond_loss_db:+.2} dB (hum={:?})",
            prof.mains_hum_hz
        );
        assert!(
            body_thdn < -75.0 && body_spur < -80.0,
            "Body filter distorted {f_hz} Hz tone: thd+n={body_thdn:.1} dB, spur={body_spur:.1} dB"
        );
        assert!(
            full_thdn < -55.0 && full_spur < -60.0,
            "Full pipeline introduced aliasing/distortion on {f_hz} Hz tone: thd+n={full_thdn:.1} dB, spur={full_spur:.1} dB"
        );
        check_parseval_slices(&out_full.samples, &format!("test5_{f_hz:.0}hz"));
    }

    // Also test Stage 1 StringState bandlimiting at high pitch (no aliasing foldback above Nyquist)
    let mut s1 = vectracraft_mono::string_state::StringState::new();
    let weights: [f64; vectracraft_mono::string_state::MODE_COUNT] =
        std::array::from_fn(|i| 1.0 / ((i + 1) as f64).powf(0.91));
    let decays: [f64; vectracraft_mono::string_state::MODE_COUNT] =
        std::array::from_fn(|i| 1.2 + 0.25 * (i + 1) as f64);
    let losses = vectracraft_mono::string_state::per_sample_losses(&decays, fs);
    let pickup = [1.0_f64; vectracraft_mono::string_state::MODE_COUNT];
    s1.repick(0.5, &weights);
    let mut high_tone = Vec::with_capacity(RATE as usize);
    let f_high = 4_000.0_f64; // k >= 6 would exceed 24 kHz Nyquist if not bandlimited!
    for _ in 0..RATE as usize {
        high_tone.push(s1.tick_cached(f_high, fs, &losses, &pickup) as f32);
    }
    // Check spectrum of high_tone below f_high (should contain ZERO aliased partials below 3800 Hz!)
    let nfft = 16_384_usize;
    let slice = &high_tone[4096..4096 + nfft];
    let fft = FftPlanner::<f64>::new().plan_fft_forward(nfft);
    let mut buf: Vec<Complex<f64>> = slice
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let w = 0.5 * (1.0 - (TAU * i as f64 / nfft as f64).cos());
            Complex::new(f64::from(s) * w, 0.0)
        })
        .collect();
    fft.process(&mut buf);
    let df = fs / nfft as f64;
    let k_fund = (f_high / df).round() as usize;
    let fund_p = buf[k_fund.saturating_sub(4)..=k_fund + 4]
        .iter()
        .map(|c| c.norm_sqr())
        .fold(0.0_f64, f64::max);
    let k_sub_max = (3500.0 / df).floor() as usize;
    let mut max_alias_p = 0.0_f64;
    let mut max_alias_hz = 0.0_f64;
    for (k, bin) in buf.iter().enumerate().take(k_sub_max + 1).skip(4) {
        let p = bin.norm_sqr();
        if p > max_alias_p {
            max_alias_p = p;
            max_alias_hz = k as f64 * df;
        }
    }
    let alias_db = 10.0 * (max_alias_p / fund_p.max(1e-24)).max(1e-18).log10();
    println!("[Test 5] Stage 1 StringState @ 4000 Hz sub-fundamental alias peak = {alias_db:.1} dB @ {max_alias_hz:.1} Hz");
    assert!(
        alias_db < -60.0,
        "Stage 1 StringState aliased above-Nyquist modes down to {max_alias_hz:.1} Hz ({alias_db:.1} dB)"
    );
}

#[test]
fn test_06_click_impulse_train() {
    let fs = f64::from(RATE);
    let n = RATE as usize * 3; // 3.0 s
    let impulse_indices: Vec<usize> = (1..=5).map(|k| (k * RATE as usize) / 2).collect(); // 0.5, 1.0, 1.5, 2.0, 2.5 s
    let mut train = vec![0.0_f32; n];
    for &idx in &impulse_indices {
        train[idx] = 1.0_f32; // single-sample 0 dBFS impulse
    }

    // 1) Bedroom Translator check
    let (cond, prof) = translation_layer::condition_bedroom_for_analysis(&train, RATE);
    assert!(
        prof.mains_hum_hz.is_none(),
        "Impulse train should not falsely trigger mains hum: {:?}",
        prof.mains_hum_hz
    );
    assert!(
        cond.iter().all(|v| v.is_finite()),
        "Translator produced non-finite samples"
    );

    // 2) Stage 1 BodyResonator
    let mut body_buf: Vec<f64> = train.iter().map(|&s| f64::from(s)).collect();
    let mut body = BodyResonator::new(fs, BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();
    let mut linear_cfg = cfg.clone();
    linear_cfg.plugin_slot.enabled = false;

    let out_lin =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &linear_cfg, &sources, &mics, &surfaces);
    let out_full =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);

    let first_imp = impulse_indices[0];
    let body_pre = peak_abs(&body_f32[..first_imp]);
    let lin_pre = peak_abs(&out_lin.samples[..first_imp]);
    let full_pre = peak_abs(&out_full.samples[..first_imp]);

    // Check decay envelope after the 5th impulse (t = 2.5 s .. 3.0 s) and between impulses 2 and 3
    let imp_idx = impulse_indices[4];
    let pk_lin = peak_abs(&out_lin.samples[imp_idx..imp_idx + 128]);
    let pk_full = peak_abs(&out_full.samples[imp_idx..imp_idx + 128]);
    let win_rel = |sig: &[f32], pk: f32, ms_a: f64, ms_b: f64| -> f64 {
        let a = imp_idx + (ms_a * 0.001 * fs).round() as usize;
        let b = (imp_idx + (ms_b * 0.001 * fs).round() as usize).min(sig.len());
        rms_db(&sig[a..b]) - 20.0 * f64::from(pk.max(1e-9)).log10()
    };
    let lin_10_50 = win_rel(&out_lin.samples, pk_lin, 10.0, 50.0);
    let lin_100_200 = win_rel(&out_lin.samples, pk_lin, 100.0, 200.0);
    let lin_300_480 = win_rel(&out_lin.samples, pk_lin, 300.0, 480.0);
    let full_10_50 = win_rel(&out_full.samples, pk_full, 10.0, 50.0);
    let full_100_200 = win_rel(&out_full.samples, pk_full, 100.0, 200.0);
    let full_300_480 = win_rel(&out_full.samples, pk_full, 300.0, 480.0);

    // Also check pre-arrival energy right before the 2nd impulse (450..495 ms after 1st impulse)
    let before_2nd =
        peak_abs(&out_lin.samples[impulse_indices[1] - (0.010 * fs) as usize..impulse_indices[1]]);
    let before_2nd_db = 20.0 * f64::from((before_2nd / pk_lin.max(1e-9)).max(1e-12)).log10();

    println!(
        "[Test 6] Pre-echo before 1st impulse: body={body_pre:.3e}, linear={lin_pre:.3e}, full={full_pre:.3e}"
    );
    println!(
        "[Test 6] Linear decay (pk={pk_lin:.4}): [10..50ms]={lin_10_50:.1} dB, [100..200ms]={lin_100_200:.1} dB, [300..480ms]={lin_300_480:.1} dB, pre-2nd(-10..0ms)={before_2nd_db:.1} dB"
    );
    let loud_full = acoustics_physics::measure_loudness_bs1770(&[&out_full.samples], RATE);
    println!(
        "[Test 6] Full+Lim decay (pk={pk_full:.4}, tp={:.2} dBTP): [10..50ms]={full_10_50:.1} dB, [100..200ms]={full_100_200:.1} dB, [300..480ms]={full_300_480:.1} dB",
        loud_full.true_peak_dbtp
    );

    check_parseval_slices(&out_full.samples, "test6_impulse_full");
    assert_eq!(
        body_pre, 0.0,
        "Body filter leaked pre-echo before first impulse: {body_pre}"
    );
    assert_eq!(
        lin_pre, 0.0,
        "Stage 3/4 leaked pre-echo before first impulse: {lin_pre}"
    );
    assert_eq!(
        full_pre, 0.0,
        "Full pipeline leaked pre-echo before first impulse: {full_pre}"
    );
    assert!(
        pk_full <= 0.892,
        "Stage 5 limiter failed to catch 0 dBFS impulse: pk={pk_full}"
    );
    assert!(
        lin_100_200 < lin_10_50 && lin_300_480 < lin_100_200,
        "Linear impulse tail did not decay monotonically: {lin_10_50:.1} -> {lin_100_200:.1} -> {lin_300_480:.1}"
    );
    assert!(
        lin_300_480 < -65.0 && full_300_480 < -65.0,
        "Extended ringing past 300-480 ms: lin={lin_300_480:.1} dB, full={full_300_480:.1} dB"
    );
    assert!(
        before_2nd_db < -60.0,
        "Residual ringing did not settle before next impulse: {before_2nd_db:.1} dB"
    );
}

#[test]
fn test_07_digital_silence() {
    let fs = f64::from(RATE);
    let n = RATE as usize * 3; // 3.0 s exact digital silence
    let silence = vec![0.0_f32; n];

    // 1) Bedroom Translator on exact silence
    let (cond, prof) = translation_layer::condition_bedroom_for_analysis(&silence, RATE);
    let translated = translation_layer::analyze_from_bedroom_recording(&silence, RATE)
        .expect("Translator should handle exact silence gracefully");
    assert_eq!(
        peak_abs(&cond),
        0.0,
        "Translator injected noise into silence"
    );
    assert_eq!(dc_offset(&cond), 0.0, "Translator injected DC into silence");
    assert!(
        prof.mains_hum_hz.is_none(),
        "False hum on silence: {:?}",
        prof.mains_hum_hz
    );
    assert_eq!(
        translated.performance.notes().len(),
        0,
        "False notes detected in silence"
    );

    // 2) Stage 1 un-picked StringState + BodyResonator
    let mut s1 = vectracraft_mono::string_state::StringState::new();
    let decays = [1.5_f64; vectracraft_mono::string_state::MODE_COUNT];
    let losses = vectracraft_mono::string_state::per_sample_losses(&decays, fs);
    let pickup = [1.0_f64; vectracraft_mono::string_state::MODE_COUNT];
    let mut s1_peak = 0.0_f64;
    for _ in 0..4096 {
        s1_peak = s1_peak.max(s1.tick_cached(220.0, fs, &losses, &pickup).abs());
    }
    assert_eq!(
        s1_peak, 0.0,
        "Un-picked StringState emitted non-zero sample"
    );

    let mut body_buf = vec![0.0_f64; n];
    let mut body = BodyResonator::new(fs, BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();
    assert_eq!(
        peak_abs(&body_f32),
        0.0,
        "BodyResonator injected noise into silence"
    );

    // 3) Full Stages 3-5 on exact silence (both preamp=0 and preamp=0.5)
    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();
    let cfg = full_post_dry_cfg();
    // Warm up pipeline once to stabilize allocator/FFT caches before timing comparisons.
    let _warmup =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);
    let mut dt_sil = std::time::Duration::MAX;
    let mut out_sil =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);
    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        out_sil =
            pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg, &sources, &mics, &surfaces);
        dt_sil = dt_sil.min(t0.elapsed());
    }

    let mut preamp_cfg = cfg.clone();
    preamp_cfg.preamp_drive = 0.5;
    let out_preamp =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &preamp_cfg, &sources, &mics, &surfaces);

    assert_eq!(
        peak_abs(&out_sil.samples),
        0.0,
        "Full pipeline injected noise into silence"
    );
    assert_eq!(
        dc_offset(&out_sil.samples),
        0.0,
        "Full pipeline injected DC into silence"
    );
    assert_eq!(
        peak_abs(&out_preamp.samples),
        0.0,
        "Preamp injected noise/DC into silence"
    );

    // 4) Denormal / subnormal slowdown check: compare active noise vs impulse-into-3s-silence tail
    // using min-of-3 sampling after warmup so transient container CPU throttling cannot trigger
    // false failures while real IEEE-754 subnormal traps (10x-100x slowdown) still fail clearly.
    let mut rng = 0xfeed_face_cafe_beef_u64;
    let active: Vec<f32> = (0..n)
        .map(|_| (xorshift64(&mut rng) * 0.25) as f32)
        .collect();
    let _warmup_act =
        pipeline::run_post_dry_pipeline(&active, RATE, &cfg, &sources, &mics, &surfaces);
    let mut dt_act = std::time::Duration::MAX;
    for _ in 0..3 {
        let t_act0 = std::time::Instant::now();
        let _out_act =
            pipeline::run_post_dry_pipeline(&active, RATE, &cfg, &sources, &mics, &surfaces);
        dt_act = dt_act.min(t_act0.elapsed());
    }

    // Seed a tiny impulse followed by 3 s of zeros to drive IIR/FDN states toward IEEE-754 subnormals
    let mut sub_in = vec![0.0_f32; n];
    sub_in[0] = 1e-25_f32;
    let mut dt_sub = std::time::Duration::MAX;
    let mut out_sub =
        pipeline::run_post_dry_pipeline(&sub_in, RATE, &cfg, &sources, &mics, &surfaces);
    for _ in 0..3 {
        let t_sub0 = std::time::Instant::now();
        let mut sub_body = BodyResonator::new(fs, BodyResonanceConfig::default());
        let mut sub_b: Vec<f64> = sub_in.iter().map(|&s| f64::from(s)).collect();
        sub_body.process_buffer(&mut sub_b);
        let sub_f32: Vec<f32> = sub_b.iter().map(|&v| v as f32).collect();
        out_sub = pipeline::run_post_dry_pipeline(&sub_f32, RATE, &cfg, &sources, &mics, &surfaces);
        dt_sub = dt_sub.min(t_sub0.elapsed());
    }

    let ratio_sil = dt_sil.as_secs_f64() / dt_act.as_secs_f64().max(1e-6);
    let ratio_sub = dt_sub.as_secs_f64() / dt_act.as_secs_f64().max(1e-6);
    println!(
        "[Test 7] Silence: peak={:.3e}, dc={:.3e}, preamp_peak={:.3e} | Timing (3s min-of-3): active={:.1} ms, silence={:.1} ms ({ratio_sil:.2}x), subnormal_tail={:.1} ms ({ratio_sub:.2}x)",
        peak_abs(&out_sil.samples),
        dc_offset(&out_sil.samples),
        peak_abs(&out_preamp.samples),
        dt_act.as_secs_f64() * 1000.0,
        dt_sil.as_secs_f64() * 1000.0,
        dt_sub.as_secs_f64() * 1000.0
    );

    assert!(
        out_sub.samples.iter().all(|v| v.is_finite()),
        "Subnormal tail produced NaN/Inf"
    );
    assert!(
        ratio_sil < 4.0,
        "Silence ran unexpectedly slowly vs active audio ({ratio_sil:.2}x)"
    );
    assert!(
        ratio_sub < 4.5,
        "Denormal/subnormal slowdown detected on decay tail ({ratio_sub:.2}x vs active)"
    );
}

fn generate_pink_noise_with_isp_peaks(rate: u32, duration_s: f64, peak_dbfs: f64) -> Vec<f32> {
    let n = (f64::from(rate) * duration_s).round() as usize;
    let mut rng = 0x55aa_1357_9bdf_2468_u64;
    // Paul Kellet's classic 1/f pinking filter
    let (mut b0, mut b1, mut b2, mut b3, mut b4, mut b5, mut b6) =
        (0.0_f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let w = xorshift64(&mut rng);
        b0 = 0.99886 * b0 + w * 0.0555179;
        b1 = 0.99332 * b1 + w * 0.0750759;
        b2 = 0.96900 * b2 + w * 0.1538520;
        b3 = 0.86650 * b3 + w * 0.3104856;
        b4 = 0.55000 * b4 + w * 0.5329522;
        b5 = -0.7616 * b5 - w * 0.0168980;
        let pink = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362;
        b6 = w * 0.115926;
        out.push(pink);
    }
    // Remove mean DC and scale pink bed so RMS is ~-18 dBFS before adding peaks
    let mean = out.iter().sum::<f64>() / out.len() as f64;
    for v in &mut out {
        *v -= mean;
    }
    let rms = (out.iter().map(|v| v * v).sum::<f64>() / out.len() as f64)
        .sqrt()
        .max(1e-12);
    let bed_gain = 10.0_f64.powf(-16.0 / 20.0) / rms;
    for v in &mut out {
        *v *= bed_gain;
    }
    // Inject periodic short high-frequency transient bursts (fs/4 = 12 kHz, 45° phase -> +3 dB ISP)
    let burst_step = (f64::from(rate) * 0.45) as usize;
    let mut pos = (f64::from(rate) * 0.25) as usize;
    while pos + 64 < n {
        for k in 0..48 {
            let env = (std::f64::consts::PI * k as f64 / 48.0).sin().powi(2);
            // 12 kHz sine at 45° offset: sample values [+, +, -, -] create +3 dB inter-sample peaks
            let carrier = (TAU * 0.25 * k as f64 + std::f64::consts::FRAC_PI_4).sin();
            out[pos + k] += 0.95 * env * carrier;
        }
        pos += burst_step;
    }
    let pk = out.iter().fold(0.0_f64, |m, &v| m.max(v.abs())).max(1e-12);
    let target_pk = 10.0_f64.powf(peak_dbfs / 20.0);
    let s = target_pk / pk;
    out.into_iter().map(|v| (v * s) as f32).collect()
}

fn max_consecutive_at_ceiling(samples: &[f32], ceiling: f32) -> usize {
    let thresh = ceiling - 1e-4;
    let mut best = 0usize;
    let mut cur = 0usize;
    let mut prev_sign = 0_i8;
    for &s in samples {
        let sign = if s >= thresh {
            1
        } else if s <= -thresh {
            -1
        } else {
            0
        };
        if sign != 0 && sign == prev_sign {
            cur += 1;
            best = best.max(cur);
        } else if sign != 0 {
            cur = 1;
            best = best.max(1);
        } else {
            cur = 0;
        }
        prev_sign = sign;
    }
    best
}

#[test]
fn test_08_near_full_scale_pink_noise_limiter_lufs() {
    let fs = f64::from(RATE);
    let pink = generate_pink_noise_with_isp_peaks(RATE, 5.0, -1.0);
    let in_loud = acoustics_physics::measure_loudness_bs1770(&[&pink], RATE);
    let in_pk = peak_abs(&pink);

    // 1) Bedroom Translator check
    let (cond, prof) = translation_layer::condition_bedroom_for_analysis(&pink, RATE);
    assert!(
        prof.mains_hum_hz.is_none(),
        "Pink noise falsely triggered hum: {:?}",
        prof.mains_hum_hz
    );
    assert!(
        cond.iter().all(|v| v.is_finite()),
        "Translator emitted non-finite on pink noise"
    );

    // 2) Full pipeline with Stage 5 PhaseLimiter (unity drive + hot drive to force true-peak limiting)
    let mut body_buf: Vec<f64> = pink.iter().map(|&s| f64::from(s)).collect();
    let mut body = BodyResonator::new(fs, BodyResonanceConfig::default());
    body.process_buffer(&mut body_buf);
    let body_f32: Vec<f32> = body_buf.iter().map(|&v| v as f32).collect();

    let sources = source_catalog();
    let mics = mic_catalog();
    let surfaces = surface_catalog();

    // (a) Standard full pipeline (unity drive, -1.0 dBFS ceiling)
    let cfg_unity = full_post_dry_cfg();
    let out_unity =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg_unity, &sources, &mics, &surfaces);
    let loud_unity = acoustics_physics::measure_loudness_bs1770(&[&out_unity.samples], RATE);

    // (b) Stage 5 limiter stress: direct hot pink+ISP signal into Stage 5 PhaseLimiter at -1.0 dBFS ceiling (amount=0.85 -> +3 dB drive)
    let mut cfg_lim_stress = full_post_dry_cfg();
    cfg_lim_stress.mic_enabled = false;
    cfg_lim_stress.room_enabled = false;
    cfg_lim_stress.plugin_slot.amount = 0.85;
    cfg_lim_stress.plugin_slot.ceiling_dbfs = -1.0;
    let out_stress =
        pipeline::run_post_dry_pipeline(&pink, RATE, &cfg_lim_stress, &sources, &mics, &surfaces);
    let loud_stress = acoustics_physics::measure_loudness_bs1770(&[&out_stress.samples], RATE);

    // (c) Full pipeline with hot drive (+3 dB) through Body -> Mic -> Room -> PhaseLimiter
    let mut cfg_full_hot = full_post_dry_cfg();
    cfg_full_hot.plugin_slot.amount = 0.85;
    cfg_full_hot.plugin_slot.ceiling_dbfs = -1.0;
    let out_full_hot =
        pipeline::run_post_dry_pipeline(&body_f32, RATE, &cfg_full_hot, &sources, &mics, &surfaces);
    let loud_full_hot = acoustics_physics::measure_loudness_bs1770(&[&out_full_hot.samples], RATE);

    let ceiling_lin = 10.0_f64.powf(-1.0 / 20.0) as f32;
    let flat_stress = max_consecutive_at_ceiling(&out_stress.samples, ceiling_lin);
    let flat_full_hot = max_consecutive_at_ceiling(&out_full_hot.samples, ceiling_lin);

    // LUFS stability across first half (0..2.5s) vs second half (2.5..5.0s)
    let half = out_unity.samples.len() / 2;
    let lufs_h1 = acoustics_physics::measure_loudness_bs1770(&[&out_unity.samples[..half]], RATE)
        .integrated_lufs;
    let lufs_h2 = acoustics_physics::measure_loudness_bs1770(&[&out_unity.samples[half..]], RATE)
        .integrated_lufs;
    let lufs_drift = (lufs_h1 - lufs_h2).abs();

    let s_h1 = acoustics_physics::measure_loudness_bs1770(&[&out_stress.samples[..half]], RATE)
        .integrated_lufs;
    let s_h2 = acoustics_physics::measure_loudness_bs1770(&[&out_stress.samples[half..]], RATE)
        .integrated_lufs;
    let s_drift = (s_h1 - s_h2).abs();

    println!(
        "[Test 8] Input pink+ISP: pk={in_pk:.4} ({:.2} dBFS), tp={:.2} dBTP, lufs={:.2}",
        20.0 * f64::from(in_pk).log10(),
        in_loud.true_peak_dbtp,
        in_loud.integrated_lufs
    );
    println!(
        "[Test 8] Full (unity): pk={:.4}, tp={:.2} dBTP, lufs={:.2} (h1={lufs_h1:.2}, h2={lufs_h2:.2}, drift={lufs_drift:.2} LU)",
        peak_abs(&out_unity.samples),
        loud_unity.true_peak_dbtp,
        loud_unity.integrated_lufs
    );
    println!(
        "[Test 8] Stage 5 ISP stress (+3dB): pk={:.4}, tp={:.2} dBTP, lufs={:.2} (drift={s_drift:.2} LU), max_flat_run={flat_stress}",
        peak_abs(&out_stress.samples),
        loud_stress.true_peak_dbtp,
        loud_stress.integrated_lufs
    );
    println!(
        "[Test 8] Full+Hot (+3dB): pk={:.4}, tp={:.2} dBTP, lufs={:.2}, max_flat_run={flat_full_hot}",
        peak_abs(&out_full_hot.samples),
        loud_full_hot.true_peak_dbtp,
        loud_full_hot.integrated_lufs
    );

    check_parseval_slices(&out_unity.samples, "test8_pink_full");
    check_parseval_slices(&out_stress.samples, "test8_pink_limiter_stress");
    assert!(
        in_loud.true_peak_dbtp > -0.5,
        "Test signal must contain > -0.5 dBTP inter-sample peaks: {:.2}",
        in_loud.true_peak_dbtp
    );
    assert!(
        loud_unity.true_peak_dbtp <= -0.95,
        "Full pipeline exceeded -1 dBTP ceiling: {:.2} dBTP",
        loud_unity.true_peak_dbtp
    );
    assert!(
        loud_stress.true_peak_dbtp <= -0.95,
        "Stage 5 true-peak limiter failed to catch inter-sample peaks: {:.2} dBTP (ceiling -1.0 dBTP)",
        loud_stress.true_peak_dbtp
    );
    assert!(
        loud_full_hot.true_peak_dbtp <= -0.95,
        "Full+Hot pipeline exceeded -1 dBTP ceiling: {:.2} dBTP",
        loud_full_hot.true_peak_dbtp
    );
    assert!(
        flat_stress <= 2 && flat_full_hot <= 2,
        "Hard clipping flat-top detected: stress_run={flat_stress}, full_hot_run={flat_full_hot}"
    );
    assert!(
        loud_unity.integrated_lufs.is_finite() && lufs_drift < 1.5 && s_drift < 1.5,
        "LUFS measurement unstable: unity_drift={lufs_drift:.2} LU, stress_drift={s_drift:.2} LU"
    );
}
